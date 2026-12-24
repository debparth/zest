//! Dialogs of the "floating" layout: the commits to push, and the list of remotes.

use std::sync::Arc;

use editor::{
    Editor,
    actions::{Backtab, Tab},
};
use file_icons::FileIcons;
use git::{
    Oid,
    repository::{
        CommitData, LogOrder, LogSource, Upstream, UpstreamTracking, UpstreamTrackingStatus,
    },
};
use gpui::{
    AnyElement, App, AppContext as _, Context, DismissEvent, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, Render, ScrollStrategy, SharedString, Subscription, Task,
    UniformListScrollHandle, WeakEntity, Window, uniform_list,
};
use menu::{Cancel, Confirm, SelectNext, SelectPrevious};
use project::git_store::{CommitDataState, CommitFile, Repository, RepositoryEvent};
use settings::Settings as _;
use ui::{Checkbox, TintColor, prelude::*};
use url::Url;
use workspace::{ModalView, Workspace};

use crate::{git_panel::GitPanel, git_panel_settings::GitPanelSettings};

const ROW_HEIGHT: Pixels = px(30.);
const MIN_ROWS: usize = 5;
const MAX_ROWS: usize = 10;

/// The text field of a small dialog. In the classic layout it is the editor alone.
pub(crate) fn dialog_field(editor: &Entity<Editor>, window: &Window, cx: &App) -> AnyElement {
    if ui::card_radius(cx).is_none() {
        return editor.clone().into_any_element();
    }
    let focused = editor.focus_handle(cx).is_focused(window);
    ui::card_field(
        h_flex().w_full().px(px(12.)).child(editor.clone()),
        focused,
        false,
        cx,
    )
    .into_any_element()
}

pub(crate) fn title_row(icon: IconName, icon_color: Color, title: impl Into<SharedString>) -> Div {
    h_flex()
        .h(px(40.))
        .px(px(14.))
        .gap_2()
        .child(Icon::new(icon).size(IconSize::Small).color(icon_color))
        .child(Label::new(title).weight(FontWeight::MEDIUM))
}

fn inner_card(cx: &App) -> Div {
    v_flex()
        .mx(px(6.))
        .p(px(6.))
        .rounded(px(10.))
        .border_1()
        .border_color(ui::card_outline_color(cx))
        .bg(cx.theme().colors().elevated_surface_background)
}

/// Pushes the current branch. In the floating layout, a dialog first lists the commits.
pub(crate) fn push(
    workspace: &mut Workspace,
    force: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(panel) = workspace.panel::<GitPanel>(cx) else {
        return;
    };
    let target = ui::card_radius(cx)
        .and_then(|_| panel.read(cx).active_repository.clone())
        .and_then(|repo| Some((PushTarget::of(repo.read(cx), force)?, repo)));
    let Some((target, repo)) = target else {
        panel.update(cx, |panel, cx| panel.push(force, false, window, cx));
        return;
    };

    let remotes = repo.update(cx, |repo, _| {
        repo.get_remotes(Some(target.branch.to_string()), true)
    });
    cx.spawn_in(window, async move |workspace, cx| {
        // Git can push to another remote than the upstream. The dialog compares with the
        // upstream, so it is only right when both are the same.
        let same_remote = matches!(
            remotes.await,
            Ok(Ok(remotes)) if remotes.len() == 1 && remotes[0].name == target.remote
        );
        workspace.update_in(cx, |workspace, window, cx| {
            if same_remote {
                workspace.toggle_modal(window, cx, |window, cx| {
                    PushModal::new(target, force, panel.downgrade(), repo, window, cx)
                });
            } else {
                panel.update(cx, |panel, cx| panel.push(force, false, window, cx));
            }
        })
    })
    .detach_and_log_err(cx);
}

/// What a push of the current branch would do.
struct PushTarget {
    branch: SharedString,
    remote: SharedString,
    remote_branch: SharedString,
    /// The commits that the branch has and its upstream does not.
    log_source: LogSource,
    ahead: u32,
    behind: u32,
}

impl PushTarget {
    /// `None` when there is nothing to show: no upstream on a remote, or no commits.
    fn of(repo: &Repository, force: bool) -> Option<Self> {
        let branch = repo.branch.as_ref()?;
        let upstream = branch.upstream.as_ref()?;
        let Upstream {
            ref_name,
            tracking: UpstreamTracking::Tracked(UpstreamTrackingStatus { ahead, behind }),
        } = upstream
        else {
            return None;
        };
        if *ahead == 0 && !(force && *behind > 0) {
            return None;
        }
        Some(Self {
            branch: branch.name().to_owned().into(),
            remote: upstream.remote_name()?.to_owned().into(),
            remote_branch: upstream.branch_name()?.to_owned().into(),
            log_source: LogSource::Branch(format!("{ref_name}..{}", branch.ref_name).into()),
            ahead: *ahead,
            behind: *behind,
        })
    }

    fn remote_label(&self) -> String {
        format!("{}/{}", self.remote, self.remote_branch)
    }
}

fn commit_count(count: u32) -> String {
    let noun = if count == 1 { "commit" } else { "commits" };
    format!("{count} {noun}")
}

/// A file that a commit changes.
struct CommitFileRow {
    name: SharedString,
    folder: SharedString,
    icon: Option<SharedString>,
    status: char,
    color: Color,
}

impl CommitFileRow {
    fn new(file: &CommitFile, cx: &App) -> Self {
        let (status, color) = match (&file.old_text, &file.new_text) {
            (None, Some(_)) => ('A', Color::Created),
            (Some(_), None) => ('D', Color::Deleted),
            _ => ('M', Color::Modified),
        };
        Self {
            name: file.path.file_name().unwrap_or_default().to_owned().into(),
            folder: file
                .path
                .parent()
                .map(|folder| folder.as_unix_str().to_owned())
                .unwrap_or_default()
                .into(),
            icon: FileIcons::get_icon(file.path.as_std_path(), cx),
            status,
            color,
        }
    }

    fn render(&self) -> AnyElement {
        h_flex()
            .h(ROW_HEIGHT)
            .w_full()
            .px(px(8.))
            .gap_2()
            .children(self.icon.clone().map(|icon| {
                Icon::from_path(icon)
                    .size(IconSize::Small)
                    .color(Color::Muted)
            }))
            .child(Label::new(self.name.clone()).color(self.color).truncate())
            .child(
                div().flex_1().min_w_0().child(
                    Label::new(self.folder.clone())
                        .size(LabelSize::Small)
                        .color(Color::Muted)
                        .truncate(),
                ),
            )
            .child(
                Label::new(self.status.to_string())
                    .size(LabelSize::Small)
                    .color(self.color)
                    .flex_none(),
            )
            .into_any_element()
    }
}

pub(crate) struct PushModal {
    target: PushTarget,
    force: bool,
    panel: WeakEntity<GitPanel>,
    repo: Entity<Repository>,
    /// The commit whose files the dialog shows, the newest one until the user selects another.
    selected: Option<Oid>,
    /// The files of the commit, `None` while they load.
    files: Option<(Oid, Option<Result<Vec<CommitFileRow>, SharedString>>)>,
    files_task: Task<()>,
    commits_scroll: UniformListScrollHandle,
    focus_handle: FocusHandle,
    _subscriptions: [Subscription; 2],
}

impl PushModal {
    fn new(
        target: PushTarget,
        force: bool,
        panel: WeakEntity<GitPanel>,
        repo: Entity<Repository>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let subscriptions = [
            cx.observe(&repo, |_, _, cx| cx.notify()),
            // The list of commits comes in parts, each with an event.
            cx.subscribe(&repo, |_, _, _: &RepositoryEvent, cx| cx.notify()),
        ];
        Self {
            target,
            force,
            panel,
            repo,
            selected: None,
            files: None,
            files_task: Task::ready(()),
            commits_scroll: UniformListScrollHandle::new(),
            focus_handle,
            _subscriptions: subscriptions,
        }
    }

    fn cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_push() {
            return;
        }
        let force = self.force;
        self.panel
            .update(cx, |panel, cx| panel.push(force, false, window, cx))
            .ok();
        cx.emit(DismissEvent);
    }

    /// Without force, a branch that only lacks commits of its upstream has nothing to push.
    fn can_push(&self) -> bool {
        self.force || self.target.ahead > 0
    }

    fn commits(&self, cx: &mut Context<Self>) -> (Vec<Oid>, Option<SharedString>) {
        self.repo.update(cx, |repo, cx| {
            let data = repo.graph_data(
                self.target.log_source.clone(),
                LogOrder::DateOrder,
                0..usize::MAX,
                cx,
            );
            let shas: Vec<_> = data.commits.iter().map(|commit| commit.sha).collect();
            let message = match data.error {
                Some(error) => Some(error),
                None if !shas.is_empty() => None,
                None if data.is_loading => Some("Loading commits…".into()),
                None => Some("No new commits".into()),
            };
            (shas, message)
        })
    }

    fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        let (shas, _) = self.commits(cx);
        let current = self
            .selected
            .and_then(|selected| shas.iter().position(|sha| *sha == selected))
            .unwrap_or(0);
        let index = current
            .saturating_add_signed(step)
            .min(shas.len().saturating_sub(1));
        if let Some(sha) = shas.get(index) {
            self.selected = Some(*sha);
            self.commits_scroll
                .scroll_to_item(index, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(1, cx);
    }

    fn select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-1, cx);
    }

    /// Reads the files of `sha`, unless the dialog has them or already waits for them.
    fn load_files(&mut self, sha: Oid, cx: &mut Context<Self>) {
        if self
            .files
            .as_ref()
            .is_some_and(|(loaded, _)| *loaded == sha)
        {
            return;
        }
        self.files = Some((sha, None));
        let diff = self.repo.update(cx, |repo, cx| {
            repo.load_commit_diff(sha.to_string(), false, cx)
        });
        self.files_task = cx.spawn(async move |this, cx| {
            let diff = diff.await;
            this.update(cx, |this, cx| {
                let files = match diff {
                    Ok(diff) => Ok(diff
                        .files
                        .iter()
                        .map(|file| CommitFileRow::new(file, cx))
                        .collect()),
                    Err(error) => Err(format!("Could not read the files: {error}").into()),
                };
                this.files = Some((sha, Some(files)));
                cx.notify();
            })
            .ok();
        });
    }

    fn render_commits(
        &self,
        shas: Vec<Oid>,
        message: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(message) = message {
            return h_flex()
                .h(ROW_HEIGHT)
                .px(px(8.))
                .child(Label::new(message).color(Color::Muted).truncate())
                .into_any_element();
        }

        let repo = self.repo.clone();
        let selected = self.selected;
        let this = cx.weak_entity();
        uniform_list("commits-to-push", shas.len(), move |range, _, cx| {
            let date_style = GitPanelSettings::get_global(cx).date_style;
            range
                .map(|index| {
                    let sha = shas[index];
                    let data = repo.update(cx, |repo, cx| {
                        match repo.fetch_commit_data(sha, false, cx) {
                            CommitDataState::Loaded(data) => Some(data.clone()),
                            CommitDataState::Loading(_) => None,
                        }
                    });
                    let this = this.clone();
                    render_commit(index, data, selected == Some(sha), date_style, cx)
                        .on_click(move |_, _, cx| {
                            this.update(cx, |this, cx| {
                                this.selected = Some(sha);
                                cx.notify();
                            })
                            .ok();
                        })
                        .into_any_element()
                })
                .collect()
        })
        .track_scroll(&self.commits_scroll)
        .size_full()
        .into_any_element()
    }

    fn render_files(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some((sha, files)) = &self.files else {
            return div().into_any_element();
        };
        let data = self.repo.update(cx, |repo, cx| {
            match repo.fetch_commit_data(*sha, false, cx) {
                CommitDataState::Loaded(data) => Some(data.clone()),
                CommitDataState::Loading(_) => None,
            }
        });
        let heading = match files {
            None => "Loading files…".into(),
            Some(Err(error)) => error.clone(),
            Some(Ok(files)) if files.len() == 1 => "1 file".into(),
            Some(Ok(files)) => format!("{} files", files.len()).into(),
        };
        v_flex()
            .size_full()
            .child(
                v_flex()
                    .flex_none()
                    .px(px(8.))
                    .py(px(5.))
                    .children(data.map(|data| Label::new(data.subject.clone()).truncate()))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Label::new(sha.display_short())
                                    .size(LabelSize::Small)
                                    .color(Color::Muted),
                            )
                            .child(
                                Label::new(heading)
                                    .size(LabelSize::Small)
                                    .color(Color::Muted)
                                    .truncate(),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .id("files-to-push")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(
                        files
                            .iter()
                            .flat_map(|files| files.iter().flatten())
                            .map(CommitFileRow::render),
                    ),
            )
            .into_any_element()
    }
}

fn render_commit(
    index: usize,
    data: Option<Arc<CommitData>>,
    selected: bool,
    date_style: settings::GitDateStyle,
    cx: &App,
) -> gpui::Stateful<Div> {
    let (subject, details) = match data {
        Some(data) => {
            let date = time::OffsetDateTime::from_unix_timestamp(data.commit_timestamp)
                .map(|date| crate::git_timestamp::format_git_date(date, date_style, cx))
                .unwrap_or_default();
            (
                data.subject.clone(),
                format!("{} · {date}", data.author_name),
            )
        }
        None => ("Loading…".into(), String::new()),
    };
    let colors = cx.theme().colors();
    h_flex()
        .id(("commit-to-push", index))
        .h(ROW_HEIGHT)
        .w_full()
        .px(px(8.))
        .gap_2()
        .rounded(px(8.))
        .map(|this| {
            if selected {
                this.bg(colors.ghost_element_selected)
            } else {
                this.hover(|this| this.bg(colors.ghost_element_hover))
            }
        })
        .child(
            Icon::new(IconName::GitCommit)
                .size(IconSize::Small)
                .color(Color::Accent),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Label::new(subject).truncate()),
        )
        .child(
            Label::new(details)
                .size(LabelSize::Small)
                .color(Color::Muted)
                .flex_none(),
        )
}

impl EventEmitter<DismissEvent> for PushModal {}
impl ModalView for PushModal {}
impl Focusable for PushModal {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PushModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (shas, message) = self.commits(cx);
        if self.selected.is_none() {
            self.selected = shas.first().copied();
        }
        if let Some(selected) = self.selected {
            self.load_files(selected, cx);
        }
        let height = ROW_HEIGHT * shas.len().clamp(MIN_ROWS, MAX_ROWS) as f32;
        let commits = self.render_commits(shas, message, cx);
        let files = self.render_files(cx);
        let can_push = self.can_push();
        let action = if self.force { "Force Push" } else { "Push" };
        let lost = (self.force && self.target.behind > 0).then(|| {
            format!(
                "Removes {} from {}",
                commit_count(self.target.behind),
                self.target.remote_label()
            )
        });
        v_flex()
            .key_context("PushModal")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .elevation_3(cx)
            .bg(cx.theme().colors().background)
            .w(rems_from_px(820_f32))
            .child(
                title_row(
                    IconName::ArrowUp,
                    Color::Accent,
                    format!("{action} Commits"),
                )
                .child(div().flex_1())
                .child(
                    IconButton::new("close-push", IconName::Close)
                        .icon_size(IconSize::Small)
                        .aria_label("Close")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                ),
            )
            .child(
                h_flex()
                    .h(ROW_HEIGHT)
                    .px(px(14.))
                    .mb(px(4.))
                    .gap_2()
                    .child(
                        Icon::new(IconName::GitBranch)
                            .size(IconSize::Small)
                            .color(Color::Accent),
                    )
                    .child(Label::new(self.target.branch.clone()).truncate())
                    .child(
                        Icon::new(IconName::ArrowRight)
                            .size(IconSize::XSmall)
                            .color(Color::Muted),
                    )
                    .child(
                        Label::new(self.target.remote_label())
                            .color(Color::Muted)
                            .truncate(),
                    ),
            )
            .child(
                h_flex()
                    .items_start()
                    .child(
                        inner_card(cx)
                            .mr_0()
                            .flex_1()
                            .min_w_0()
                            .child(div().w_full().h(height).child(commits)),
                    )
                    .child(
                        inner_card(cx)
                            .w(px(310.))
                            .flex_none()
                            .child(div().w_full().h(height).child(files)),
                    ),
            )
            .child(
                h_flex()
                    .p(px(12.))
                    .gap_2()
                    .child(
                        div().flex_1().min_w_0().child(match lost {
                            Some(lost) => Label::new(lost).color(Color::Warning).truncate(),
                            None => {
                                Label::new(format!("{} to push", commit_count(self.target.ahead)))
                                    .color(Color::Muted)
                                    .truncate()
                            }
                        }),
                    )
                    .child(
                        Checkbox::new("force-push", self.force.into())
                            .label("Force push")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.force = !this.force;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("cancel-push", "Cancel")
                            .size(ButtonSize::Large)
                            .style(ButtonStyle::Outlined)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    )
                    .child(
                        Button::new("confirm-push", action)
                            .size(ButtonSize::Large)
                            .style(ButtonStyle::Tinted(TintColor::Accent))
                            .disabled(!can_push)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.confirm(&Confirm, window, cx)
                            })),
                    ),
            )
    }
}

/// Opens the list of remotes of the active repository.
pub(crate) fn manage_remotes(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(repo) = workspace.project().read(cx).active_repository(cx) else {
        return;
    };
    workspace.toggle_modal(window, cx, |window, cx| RemotesModal::new(repo, window, cx));
}

pub(crate) struct RemotesModal {
    repo: Entity<Repository>,
    /// Name and address of each remote, `None` until they are read.
    remotes: Option<Vec<(SharedString, SharedString)>>,
    name_editor: Entity<Editor>,
    url_editor: Entity<Editor>,
    error: Option<SharedString>,
    task: Task<()>,
}

impl RemotesModal {
    fn new(repo: Entity<Repository>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut field = |placeholder: &str| {
            cx.new(|cx| {
                let mut editor = Editor::single_line(window, cx);
                editor.set_placeholder_text(placeholder, window, cx);
                editor
            })
        };
        let name_editor = field("Name");
        let url_editor = field("https://github.com/owner/repo.git");
        let mut this = Self {
            repo,
            remotes: None,
            name_editor,
            url_editor,
            error: None,
            task: Task::ready(()),
        };
        this.load(cx);
        this
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let urls = self.repo.update(cx, |repo, _| repo.remote_urls());
        self.task = cx.spawn(async move |this, cx| {
            let result = urls.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(Ok(urls)) => {
                        let mut remotes: Vec<(SharedString, SharedString)> = urls
                            .into_iter()
                            .map(|(name, url)| (name.into(), without_password(&url).into()))
                            .collect();
                        remotes.sort();
                        this.remotes = Some(remotes);
                    }
                    Ok(Err(error)) => this.error = Some(error.to_string().into()),
                    Err(_) => this.error = Some("Could not read the remotes".into()),
                }
                cx.notify();
            })
            .ok();
        });
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name_editor.read(cx).text(cx).trim().to_owned();
        let url = self.url_editor.read(cx).text(cx).trim().to_owned();
        if let Err(error) = check_remote(&name, &url) {
            self.error = Some(error.into());
            cx.notify();
            return;
        }
        let created = self
            .repo
            .update(cx, |repo, _| repo.create_remote(name, url));
        self.task = cx.spawn_in(window, async move |this, cx| {
            let result = created.await;
            this.update_in(cx, |this, window, cx| match result {
                Ok(Ok(())) => {
                    this.error = None;
                    for editor in [&this.name_editor, &this.url_editor] {
                        editor.update(cx, |editor, cx| editor.clear(window, cx));
                    }
                    this.name_editor.focus_handle(cx).focus(window, cx);
                    this.load(cx);
                }
                Ok(Err(error)) => {
                    this.error = Some(error.to_string().trim().to_owned().into());
                    cx.notify();
                }
                Err(_) => {
                    this.error = Some("The operation was cancelled".into());
                    cx.notify();
                }
            })
            .ok();
        });
    }

    fn cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
    }

    /// Enter goes from the name to an empty address, then adds the remote.
    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if self.name_editor.focus_handle(cx).is_focused(window)
            && self.url_editor.read(cx).is_empty(cx)
        {
            self.url_editor.focus_handle(cx).focus(window, cx);
        } else {
            self.add(window, cx);
        }
    }

    fn switch_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = if self.name_editor.focus_handle(cx).is_focused(window) {
            &self.url_editor
        } else {
            &self.name_editor
        };
        editor.focus_handle(cx).focus(window, cx);
        cx.notify();
    }
}

fn check_remote(name: &str, url: &str) -> Result<(), &'static str> {
    if name.is_empty() || url.is_empty() {
        return Err("Enter a name and an address");
    }
    // Git would read these as options.
    if name.starts_with('-') || url.starts_with('-') {
        return Err("A name or an address cannot start with a hyphen");
    }
    Ok(())
}

/// The address without the password or token that it can contain.
fn without_password(url: &str) -> String {
    match Url::parse(url) {
        Ok(mut parsed) if parsed.password().is_some() => {
            parsed.set_password(None).ok();
            parsed.to_string()
        }
        _ => url.to_owned(),
    }
}

impl EventEmitter<DismissEvent> for RemotesModal {}
impl ModalView for RemotesModal {}
impl Focusable for RemotesModal {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.name_editor.focus_handle(cx)
    }
}

impl Render for RemotesModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let message = match &self.remotes {
            None => Some("Loading remotes…"),
            Some(remotes) if remotes.is_empty() => Some("No remotes yet"),
            Some(_) => None,
        };
        let rows = self.remotes.iter().flatten().map(|(name, url)| {
            h_flex()
                .h(ROW_HEIGHT)
                .flex_none()
                .px(px(12.))
                .gap_2()
                .child(
                    Icon::new(IconName::Cloud)
                        .size(IconSize::Small)
                        .color(Color::Accent),
                )
                .child(Label::new(name.clone()).flex_none())
                .child(
                    Label::new(url.clone())
                        .size(LabelSize::Small)
                        .color(Color::Muted)
                        .truncate(),
                )
        });
        v_flex()
            .key_context("RemotesModal")
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(|this, _: &Tab, window, cx| this.switch_field(window, cx)))
            .on_action(cx.listener(|this, _: &Backtab, window, cx| this.switch_field(window, cx)))
            .elevation_3(cx)
            .bg(cx.theme().colors().background)
            .w(rems_from_px(620_f32))
            .child(title_row(IconName::Cloud, Color::Default, "Remotes"))
            .child(
                inner_card(cx)
                    .id("remotes")
                    .max_h(ROW_HEIGHT * MAX_ROWS as f32 + px(14.))
                    .overflow_y_scroll()
                    .children(message.map(|message| {
                        h_flex()
                            .h(ROW_HEIGHT)
                            .px(px(12.))
                            .child(Label::new(message).color(Color::Muted))
                    }))
                    .children(rows),
            )
            .child(
                h_flex()
                    .p(px(12.))
                    .gap_2()
                    .child(div().w(px(150.)).flex_none().child(dialog_field(
                        &self.name_editor,
                        window,
                        cx,
                    )))
                    .child(div().flex_1().min_w_0().child(dialog_field(
                        &self.url_editor,
                        window,
                        cx,
                    )))
                    .child(
                        Button::new("add-remote", "Add")
                            .size(ButtonSize::Large)
                            .style(ButtonStyle::Tinted(TintColor::Accent))
                            .on_click(cx.listener(|this, _, window, cx| this.add(window, cx))),
                    ),
            )
            .children(self.error.clone().map(|error| {
                div()
                    .px(px(14.))
                    .pb(px(12.))
                    .child(Label::new(error).size(LabelSize::Small).color(Color::Error))
            }))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use fs::FakeFs;
    use git::repository::InitialGraphCommitData;
    use gpui::{TestAppContext, VisualTestContext};
    use project::Project;
    use serde_json::json;
    use settings::SettingsStore;
    use theme::LoadThemes;
    use util::path;
    use workspace::MultiWorkspace;

    use super::*;

    async fn setup(
        ahead: u32,
        behind: u32,
        push_remote: &str,
        cx: &mut TestAppContext,
    ) -> (Entity<Workspace>, VisualTestContext) {
        zlog::init_test();
        cx.update(|cx| {
            let store = SettingsStore::test(cx);
            cx.set_global(store);
            theme_settings::init(LoadThemes::JustBase, cx);
            language_model::init(cx);
            editor::init(cx);
            crate::init(cx);
            cx.set_global(ui::CardRadius(Some(px(16.))));
        });
        let fs = FakeFs::new(cx.background_executor.clone());
        fs.insert_tree(path!("/project"), json!({ ".git": {}, "file": "text" }))
            .await;
        fs.with_git_state(path!("/project/.git").as_ref(), true, |state| {
            state.current_branch_name = Some("main".into());
            state.branches.insert("main".into());
            state.branch_upstreams.insert(
                "main".into(),
                Upstream {
                    ref_name: "refs/remotes/origin/main".into(),
                    tracking: UpstreamTracking::Tracked(UpstreamTrackingStatus { ahead, behind }),
                },
            );
            state
                .remotes
                .insert(push_remote.into(), "https://example.com/a.git".into());
            state.graph_commits = vec![Arc::new(InitialGraphCommitData {
                sha: "1111111111111111111111111111111111111111".parse().unwrap(),
                parents: Default::default(),
                ref_names: Vec::new(),
            })];
        })
        .unwrap();

        let project = Project::test(fs, [Path::new(path!("/project"))], cx).await;
        let window =
            cx.add_window(|window, cx| MultiWorkspace::test_new(project.clone(), window, cx));
        let workspace = window
            .read_with(cx, |multi, _| multi.workspace().clone())
            .unwrap();
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();
        let panel = workspace.update_in(&mut cx, GitPanel::new);
        workspace.update_in(&mut cx, |workspace, window, cx| {
            workspace.add_panel(panel, window, cx)
        });
        cx.run_until_parked();
        (workspace, cx)
    }

    #[gpui::test]
    async fn test_push_lists_commits_first(cx: &mut TestAppContext) {
        let (workspace, mut cx) = setup(1, 0, "origin", cx).await;
        workspace.update_in(&mut cx, |workspace, window, cx| {
            push(workspace, false, window, cx)
        });
        cx.run_until_parked();

        let modal = workspace
            .read_with(&cx, |workspace, cx| workspace.active_modal::<PushModal>(cx))
            .expect("the dialog opens before the push");
        modal.read_with(&cx, |modal, _| {
            assert_eq!(modal.target.remote_label(), "origin/main");
            assert_eq!(
                modal.target.log_source,
                LogSource::Branch("refs/remotes/origin/main..refs/heads/main".into())
            );
        });

        modal.read_with(&cx, |modal, _| {
            let (sha, files) = modal.files.as_ref().expect("the newest commit is selected");
            assert_eq!(Some(*sha), modal.selected);
            assert!(files.is_some(), "the files are read");
        });

        cx.dispatch_action(Cancel);
        assert!(workspace.read_with(&cx, |workspace, cx| {
            workspace.active_modal::<PushModal>(cx).is_none()
        }));
    }

    #[gpui::test]
    async fn test_push_target(cx: &mut TestAppContext) {
        let (workspace, cx) = setup(0, 2, "origin", cx).await;
        workspace.read_with(&cx, |workspace, cx| {
            let repo = workspace.project().read(cx).active_repository(cx).unwrap();
            let repo = repo.read(cx);
            assert!(PushTarget::of(repo, false).is_none());
            assert_eq!(PushTarget::of(repo, true).unwrap().behind, 2);
        });
    }

    #[gpui::test]
    async fn test_nothing_to_push_without_force(cx: &mut TestAppContext) {
        let (workspace, mut cx) = setup(0, 2, "origin", cx).await;
        workspace.update_in(&mut cx, |workspace, window, cx| {
            push(workspace, true, window, cx)
        });
        cx.run_until_parked();
        let modal = workspace
            .read_with(&cx, |workspace, cx| workspace.active_modal::<PushModal>(cx))
            .unwrap();
        modal.update_in(&mut cx, |modal, window, cx| {
            assert!(modal.can_push());
            modal.force = false;
            modal.confirm(&Confirm, window, cx);
        });
        cx.run_until_parked();
        assert!(
            workspace.read_with(&cx, |workspace, cx| {
                workspace.active_modal::<PushModal>(cx).is_some()
            }),
            "the dialog stays open"
        );
    }

    #[gpui::test]
    async fn test_add_remote(cx: &mut TestAppContext) {
        let (workspace, mut cx) = setup(0, 0, "origin", cx).await;
        workspace.update_in(&mut cx, manage_remotes);
        cx.run_until_parked();
        let modal = workspace
            .read_with(&cx, |workspace, cx| {
                workspace.active_modal::<RemotesModal>(cx)
            })
            .unwrap();

        modal.update_in(&mut cx, |modal, window, cx| {
            modal
                .name_editor
                .update(cx, |editor, cx| editor.set_text("fork", window, cx));
            modal.url_editor.update(cx, |editor, cx| {
                editor.set_text("https://me:secret@example.com/b.git", window, cx)
            });
            modal.add(window, cx);
        });
        cx.run_until_parked();

        modal.read_with(&cx, |modal, cx| {
            assert_eq!(modal.error, None);
            assert_eq!(
                modal.remotes.as_deref().unwrap(),
                [
                    ("fork".into(), "https://me@example.com/b.git".into()),
                    ("origin".into(), "https://example.com/a.git".into()),
                ]
            );
            assert!(modal.name_editor.read(cx).is_empty(cx));
        });
    }

    #[test]
    fn test_check_remote() {
        assert!(check_remote("fork", "git@example.com:a/b.git").is_ok());
        assert!(check_remote("", "https://example.com").is_err());
        assert!(check_remote("fork", "").is_err());
        assert!(check_remote("--mirror=push", "https://example.com").is_err());
        assert!(check_remote("fork", "--upload-pack=x").is_err());
    }

    #[test]
    fn test_without_password() {
        assert_eq!(
            without_password("https://me:token@example.com/a.git"),
            "https://me@example.com/a.git"
        );
        assert_eq!(
            without_password("git@example.com:a/b.git"),
            "git@example.com:a/b.git"
        );
    }
}
