//! Keeps a copy of a local file each time it is saved, so that earlier versions can be
//! seen and restored without Git. The copies are plain files in the data folder of the app.

use std::{
    cell::Cell,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::Result;
use collections::HashMap;
use fs::{Fs, RemoveOptions};
use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, Global, Subscription, Task, WeakEntity,
};
use language::{Buffer, BufferEvent, BufferId, Rope};
use project::{Project, buffer_store::BufferStoreEvent};
use settings::Settings as _;
use sha2::{Digest as _, Sha256};
use util::ResultExt as _;
use workspace::WorkspaceSettings;

const MAX_VERSIONS: usize = 100;
const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const MAX_FILE_SIZE: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VersionKind {
    BeforeSave,
    BeforeDiskChange,
    Saved,
    DiskChange,
}

impl VersionKind {
    const ALL: [Self; 4] = [
        Self::BeforeSave,
        Self::BeforeDiskChange,
        Self::Saved,
        Self::DiskChange,
    ];

    fn file_name(self) -> &'static str {
        match self {
            Self::BeforeSave => "before-save",
            Self::BeforeDiskChange => "before-disk-change",
            Self::Saved => "saved",
            Self::DiskChange => "disk-change",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::BeforeSave => "Before the first save",
            Self::BeforeDiskChange => "Before the change on disk",
            Self::Saved => "Saved",
            Self::DiskChange => "Changed on disk",
        }
    }
}

/// One copy of a file. The name of the copy is its time and its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Version {
    pub(crate) time: SystemTime,
    pub(crate) kind: VersionKind,
    pub(crate) path: PathBuf,
}

impl Version {
    fn new(folder: &Path, time: SystemTime, kind: VersionKind) -> Self {
        let milliseconds = time
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        Self {
            time,
            kind,
            path: folder.join(format!("{milliseconds:015}.{}", kind.file_name())),
        }
    }

    fn from_path(path: PathBuf) -> Option<Self> {
        let (milliseconds, kind) = path.file_name()?.to_str()?.split_once('.')?;
        Some(Self {
            time: UNIX_EPOCH + Duration::from_millis(milliseconds.parse().ok()?),
            kind: VersionKind::ALL
                .into_iter()
                .find(|candidate| candidate.file_name() == kind)?,
            path,
        })
    }
}

fn history_root() -> PathBuf {
    paths::data_dir().join("local_history")
}

fn history_folder(file: &Path) -> PathBuf {
    let hash = Sha256::digest(file.as_os_str().as_encoded_bytes());
    history_root().join(format!("{hash:x}"))
}

/// The versions of a file, the newest first.
pub(crate) async fn versions(fs: &dyn Fs, file: &Path) -> Vec<Version> {
    versions_in(fs, &history_folder(file)).await
}

async fn versions_in(fs: &dyn Fs, folder: &Path) -> Vec<Version> {
    let mut versions = Vec::new();
    // The folder does not exist before the first save.
    if let Ok(mut paths) = fs.read_dir(folder).await {
        while let Some(path) = paths.next().await {
            versions.extend(path.ok().and_then(Version::from_path));
        }
    }
    versions.sort_by(|left, right| right.path.cmp(&left.path));
    versions
}

/// A new text of a file, and the text that it had before.
struct Change {
    file: PathBuf,
    kind: VersionKind,
    time: SystemTime,
    text: Rope,
    previous: Rope,
    previous_time: SystemTime,
}

async fn write_change(fs: &dyn Fs, change: Change) -> Result<()> {
    let folder = history_folder(&change.file);
    let mut versions = versions_in(fs, &folder).await;
    let text = change.text.to_string();
    match versions.first() {
        Some(newest) => {
            if fs
                .load(&newest.path)
                .await
                .is_ok_and(|newest| newest == text)
            {
                return Ok(());
            }
        }
        None => {
            create_private_dir(fs, &folder).await?;
            let previous = change.previous.to_string();
            // A new file has nothing before its first save.
            if previous == text {
                return Ok(());
            }
            if !previous.is_empty() {
                let kind = match change.kind {
                    VersionKind::DiskChange => VersionKind::BeforeDiskChange,
                    _ => VersionKind::BeforeSave,
                };
                let time = change
                    .previous_time
                    .min(change.time - Duration::from_millis(1));
                let version = Version::new(&folder, time, kind);
                fs.atomic_write(version.path.clone(), previous).await?;
                versions.push(version);
            }
        }
    }

    let version = Version::new(&folder, change.time, change.kind);
    fs.atomic_write(version.path.clone(), text).await?;
    versions.insert(0, version);
    remove_old_versions(fs, versions, change.time).await;
    Ok(())
}

async fn create_private_dir(fs: &dyn Fs, folder: &Path) -> Result<()> {
    fs.create_dir(folder).await?;
    #[cfg(unix)]
    if !fs.is_fake() {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(history_root(), std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// `versions` has the newest first. The newest one always stays.
async fn remove_old_versions(fs: &dyn Fs, versions: Vec<Version>, now: SystemTime) {
    for (index, version) in versions.into_iter().enumerate().skip(1) {
        let age = now.duration_since(version.time).unwrap_or_default();
        if index >= MAX_VERSIONS || age > MAX_AGE {
            fs.remove_file(&version.path, RemoveOptions::default())
                .await
                .log_err();
        }
    }
}

/// Removes the folders of files that did not change for `MAX_AGE`.
async fn remove_old_folders(fs: &dyn Fs, now: SystemTime) {
    let Ok(mut folders) = fs.read_dir(&history_root()).await else {
        return;
    };
    while let Some(folder) = folders.next().await {
        let Ok(folder) = folder else { continue };
        let versions = versions_in(fs, &folder).await;
        let is_old = versions
            .first()
            .is_some_and(|newest| now.duration_since(newest.time).unwrap_or_default() > MAX_AGE);
        if is_old {
            for version in versions {
                fs.remove_file(&version.path, RemoveOptions::default())
                    .await
                    .log_err();
            }
            // The folder stays when it holds a file that is not from here.
            fs.remove_dir(&folder, RemoveOptions::default())
                .await
                .log_err();
        }
    }
}

struct WatchedBuffer {
    text: Rope,
    time: SystemTime,
    _subscription: Subscription,
}

/// Sent after a new version of this file was written.
pub(crate) struct VersionAdded(pub(crate) Arc<Path>);

pub(crate) struct LocalHistoryRecorder {
    buffers: HashMap<BufferId, WatchedBuffer>,
    changes: mpsc::UnboundedSender<(Arc<dyn Fs>, Change)>,
    _write_task: Task<()>,
}

struct GlobalRecorder(Entity<LocalHistoryRecorder>);

impl Global for GlobalRecorder {}
impl EventEmitter<VersionAdded> for LocalHistoryRecorder {}

pub(crate) fn init(cx: &mut App) {
    let recorder = cx.new(LocalHistoryRecorder::new);
    cx.set_global(GlobalRecorder(recorder.clone()));

    let cleaned = Cell::new(false);
    cx.observe_new(move |project: &mut Project, _, cx| {
        let fs = project.fs().clone();
        if !cleaned.replace(true) {
            let fs = fs.clone();
            cx.background_spawn(
                async move { remove_old_folders(fs.as_ref(), SystemTime::now()).await },
            )
            .detach();
        }
        let buffer_store = project.buffer_store().clone();
        recorder.update(cx, |_, cx| {
            cx.subscribe(&buffer_store, move |this, _, event, cx| {
                this.buffer_store_event(&fs, event, cx)
            })
            .detach();
        });
    })
    .detach();
}

impl LocalHistoryRecorder {
    pub(crate) fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalRecorder>().0.clone()
    }

    fn new(cx: &mut Context<Self>) -> Self {
        let (changes, mut receiver) = mpsc::unbounded::<(Arc<dyn Fs>, Change)>();
        // One change at a time, so that the versions keep their order.
        let _write_task = cx.spawn(async move |this: WeakEntity<Self>, cx| {
            while let Some((fs, change)) = receiver.next().await {
                let file: Arc<Path> = change.file.as_path().into();
                let written = cx
                    .background_spawn(async move { write_change(fs.as_ref(), change).await })
                    .await
                    .log_err();
                if written.is_some() {
                    this.update(cx, |_, cx| cx.emit(VersionAdded(file))).ok();
                }
            }
        });
        Self {
            buffers: HashMap::default(),
            changes,
            _write_task,
        }
    }

    fn buffer_store_event(
        &mut self,
        fs: &Arc<dyn Fs>,
        event: &BufferStoreEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            BufferStoreEvent::BufferAdded(buffer) => {
                let fs = fs.clone();
                let subscription = cx.subscribe(buffer, move |this, buffer, event, cx| {
                    let kind = match event {
                        BufferEvent::Saved => VersionKind::Saved,
                        BufferEvent::Reloaded => VersionKind::DiskChange,
                        _ => return,
                    };
                    this.record(&fs, &buffer, kind, cx);
                });
                let buffer = buffer.read(cx);
                self.buffers.insert(
                    buffer.remote_id(),
                    WatchedBuffer {
                        text: buffer.as_rope().clone(),
                        time: SystemTime::now(),
                        _subscription: subscription,
                    },
                );
            }
            BufferStoreEvent::BufferDropped(buffer_id) => {
                self.buffers.remove(buffer_id);
            }
            _ => {}
        }
    }

    fn record(
        &mut self,
        fs: &Arc<dyn Fs>,
        buffer: &Entity<Buffer>,
        kind: VersionKind,
        cx: &mut Context<Self>,
    ) {
        let buffer = buffer.read(cx);
        let Some(watched) = self.buffers.get_mut(&buffer.remote_id()) else {
            return;
        };
        // The user can type while the file is being saved.
        let text = if buffer.is_dirty() {
            buffer.rope_for_version(buffer.saved_version())
        } else {
            buffer.as_rope().clone()
        };
        let time = SystemTime::now();
        let previous = std::mem::replace(&mut watched.text, text.clone());
        let previous_time = std::mem::replace(&mut watched.time, time);

        let Some(file) = buffer.file() else {
            return;
        };
        if !WorkspaceSettings::get_global(cx).local_history
            || file.is_private()
            || text.len() > MAX_FILE_SIZE
            || previous.len() > MAX_FILE_SIZE
        {
            return;
        }
        let Some(file) = file.as_local().map(|file| file.abs_path(cx)) else {
            return;
        };
        if file.starts_with(history_root()) {
            return;
        }
        self.changes
            .unbounded_send((
                fs.clone(),
                Change {
                    file,
                    kind,
                    time,
                    text,
                    previous,
                    previous_time,
                },
            ))
            .log_err();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, UpdateGlobal};
    use project::FakeFs;
    use serde_json::json;
    use settings::SettingsStore;
    use util::path;

    fn init_test(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let settings = SettingsStore::test(cx);
            cx.set_global(settings);
            theme_settings::init(theme::LoadThemes::JustBase, cx);
            super::init(cx);
        });
    }

    async fn texts(fs: &FakeFs, file: &str) -> Vec<(VersionKind, String)> {
        let mut texts = Vec::new();
        for version in versions(fs, Path::new(file)).await {
            texts.push((version.kind, fs.load(&version.path).await.expect("a copy")));
        }
        texts
    }

    async fn save(
        project: &Entity<Project>,
        buffer: &Entity<Buffer>,
        text: &str,
        cx: &mut TestAppContext,
    ) {
        buffer.update(cx, |buffer, cx| buffer.set_text(text, cx));
        project
            .update(cx, |project, cx| project.save_buffer(buffer.clone(), cx))
            .await
            .expect("the file is saved");
        cx.run_until_parked();
    }

    #[gpui::test]
    async fn test_saves_and_disk_changes_are_kept(cx: &mut TestAppContext) {
        init_test(cx);
        cx.executor().allow_parking();
        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(
            path!("/project"),
            json!({ "a.txt": "one", ".env": "KEY=1" }),
        )
        .await;
        let project = Project::test(fs.clone(), [path!("/project").as_ref()], cx).await;
        let open = |path: &'static str, cx: &mut TestAppContext| {
            project.update(cx, |project, cx| project.open_local_buffer(path, cx))
        };

        let buffer = open(path!("/project/a.txt"), cx).await.expect("a buffer");
        assert_eq!(texts(&fs, path!("/project/a.txt")).await, []);

        save(&project, &buffer, "two", cx).await;
        save(&project, &buffer, "two", cx).await;
        fs.insert_file(path!("/project/a.txt"), b"three".to_vec())
            .await;
        cx.run_until_parked();
        assert_eq!(
            texts(&fs, path!("/project/a.txt")).await,
            [
                (VersionKind::DiskChange, "three".to_string()),
                (VersionKind::Saved, "two".to_string()),
                (VersionKind::BeforeSave, "one".to_string()),
            ],
            "an unchanged file must not add a version"
        );

        let private = open(path!("/project/.env"), cx).await.expect("a buffer");
        save(&project, &private, "KEY=2", cx).await;
        assert_eq!(texts(&fs, path!("/project/.env")).await, []);

        cx.update(|cx| {
            SettingsStore::update_global(cx, |store, cx| {
                store.update_user_settings(cx, |settings| {
                    settings.workspace.local_history = Some(false);
                });
            });
        });
        save(&project, &buffer, "four", cx).await;
        assert_eq!(texts(&fs, path!("/project/a.txt")).await.len(), 3);
    }

    #[gpui::test]
    async fn test_old_versions_are_removed(cx: &mut TestAppContext) {
        let fs = FakeFs::new(cx.executor());
        let now = SystemTime::now();
        let folder = history_folder(Path::new("/a.txt"));
        fs.create_dir(&folder).await.expect("a folder");
        let day = Duration::from_secs(24 * 60 * 60);
        let ages = (0..MAX_VERSIONS + 5)
            .map(|index| Duration::from_secs(index as u64))
            .chain([day * 31]);
        for age in ages {
            let version = Version::new(&folder, now - age, VersionKind::Saved);
            fs.insert_file(&version.path, Vec::new()).await;
        }
        remove_old_versions(fs.as_ref(), versions_in(fs.as_ref(), &folder).await, now).await;
        let left = versions_in(fs.as_ref(), &folder).await;
        assert_eq!(left.len(), MAX_VERSIONS);
        assert!(left.iter().all(|version| version.time > now - day));

        remove_old_versions(fs.as_ref(), left, now + day * 40).await;
        assert_eq!(
            versions_in(fs.as_ref(), &folder).await.len(),
            1,
            "the newest version stays"
        );

        remove_old_folders(fs.as_ref(), now + day * 40).await;
        assert!(!fs.is_dir(&folder).await);
    }
}
