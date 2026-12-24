//! The Local History panel: the earlier versions of the current file, with a comparison
//! and a way to go back to each of them.

use std::{path::Path, sync::Arc, time::Duration};

use anyhow::Result;
use editor::{Editor, EditorEvent};
use gpui::{
    Action, AnyElement, App, AppContext as _, Context, Entity, EntityId, EventEmitter, FocusHandle,
    Focusable, Render, ScrollHandle, SharedString, Subscription, Task, WeakEntity, Window,
};
use menu::{Confirm, SelectNext, SelectPrevious};
use project::{Fs, Project};
use time::{OffsetDateTime, UtcOffset};
use time_format::TimestampFormat;
use ui::{Tooltip, WithScrollbar as _, prelude::*};
use workspace::{
    Item, Workspace,
    item::ItemEvent,
    item_panel::{DockedItem, ItemPanel, item_panel_buttons},
    notifications::NotifyTaskExt as _,
};
use zed_actions::local_history::Open;

use crate::{
    git_timestamp::format_git_timestamp,
    local_history_store::{self, LocalHistoryRecorder, Version, VersionAdded},
    text_diff_view::TextDiffView,
};

const ROW_HEIGHT: Pixels = px(28.);
const REFRESH_INTERVAL: Duration = Duration::from_secs(30);

pub(crate) fn register(workspace: &mut Workspace) {
    workspace.register_action(|workspace, _: &Open, window, cx| {
        if ItemPanel::<LocalHistory>::open(workspace, None, window, cx).is_some() {
            return;
        }
        // The classic layout shows it as a tab.
        if let Some(existing) = workspace.item_of_type::<LocalHistory>(cx) {
            workspace.activate_item(&existing, true, true, window, cx);
        } else if let Some(view) = LocalHistory::create(workspace, window, cx) {
            workspace.add_item_to_active_pane(Box::new(view), None, true, window, cx);
        }
    });
}

pub fn add_panel(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    ItemPanel::<LocalHistory>::add_to(workspace, window, cx);
}

pub struct LocalHistory {
    workspace: WeakEntity<Workspace>,
    project: Entity<Project>,
    fs: Arc<dyn Fs>,
    focus_handle: FocusHandle,
    file: Option<Arc<Path>>,
    versions: Vec<Version>,
    selected: usize,
    scroll_handle: ScrollHandle,
    /// The comparison that this view opened last. The next one takes its place.
    comparison: Option<EntityId>,
    docked: bool,
    load_task: Task<()>,
    _refresh_task: Task<()>,
    _subscriptions: [Subscription; 2],
}

impl LocalHistory {
    fn new(
        file: Option<Arc<Path>>,
        workspace: Entity<Workspace>,
        project: Entity<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _subscriptions = [
            cx.subscribe_in(&workspace, window, |this, workspace, event, _, cx| {
                if matches!(event, workspace::Event::ActiveItemChanged)
                    && let Some(file) = active_file(workspace.read(cx), cx)
                    && this.file.as_ref() != Some(&file)
                {
                    this.file = Some(file);
                    this.versions.clear();
                    this.selected = 0;
                    this.load(cx);
                }
            }),
            cx.subscribe(
                &LocalHistoryRecorder::global(cx),
                |this, _, VersionAdded(file), cx| {
                    if this.file.as_ref() == Some(file) {
                        this.load(cx);
                    }
                },
            ),
        ];
        let mut this = Self {
            workspace: workspace.downgrade(),
            fs: project.read(cx).fs().clone(),
            project,
            focus_handle: cx.focus_handle(),
            file,
            versions: Vec::new(),
            selected: 0,
            scroll_handle: ScrollHandle::new(),
            comparison: None,
            docked: false,
            load_task: Task::ready(()),
            // The rows show how long ago each version was written.
            _refresh_task: cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(REFRESH_INTERVAL).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }),
            _subscriptions,
        };
        this.load(cx);
        this
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(file) = self.file.clone() else {
            return;
        };
        let fs = self.fs.clone();
        self.load_task = cx.spawn(async move |this, cx| {
            let versions = cx
                .background_spawn(
                    async move { local_history_store::versions(fs.as_ref(), &file).await },
                )
                .await;
            this.update(cx, |this, cx| {
                // The selection stays on its version when a new one comes above it.
                let selected = this.versions.get(this.selected).cloned();
                this.selected = selected
                    .and_then(|selected| versions.iter().position(|one| *one == selected))
                    .unwrap_or(0);
                this.versions = versions;
                cx.notify();
            })
            .ok();
        });
    }

    fn file_name(&self) -> SharedString {
        self.file
            .as_ref()
            .and_then(|file| file.file_name())
            .map(|name| name.to_string_lossy().into_owned().into())
            .unwrap_or_default()
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index.min(self.versions.len().saturating_sub(1));
        let headers = self.versions[..self.selected.min(self.versions.len())]
            .windows(2)
            .filter(|pair| local_time(&pair[0]).date() != local_time(&pair[1]).date())
            .count();
        self.scroll_handle
            .scroll_to_item(self.selected + headers + 1);
        cx.notify();
    }

    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.selected + 1, cx);
    }

    fn select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.selected.saturating_sub(1), cx);
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.compare(self.selected, window, cx);
    }

    /// The text of the version and the buffer of the file as it is now.
    fn read_version(
        &self,
        version: &Version,
        cx: &mut Context<Self>,
    ) -> Option<Task<Result<(String, Entity<language::Buffer>)>>> {
        let file = self.file.clone()?;
        let fs = self.fs.clone();
        let path = version.path.clone();
        let buffer = self
            .project
            .update(cx, |project, cx| project.open_local_buffer(file, cx));
        Some(cx.spawn(async move |_, _| anyhow::Ok((fs.load(&path).await?, buffer.await?))))
    }

    /// Shows what changed between the version and the current text.
    fn compare(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(version) = self.versions.get(index).cloned() else {
            return;
        };
        self.select(index, cx);
        let Some(read) = self.read_version(&version, cx) else {
            return;
        };
        let label: SharedString = format!("{} {}", self.file_name(), clock(&version)).into();
        let workspace = self.workspace.clone();
        cx.spawn_in(window, async move |this, cx| {
            let (text, buffer) = read.await?;
            let view = workspace
                .update_in(cx, |workspace, window, cx| {
                    TextDiffView::open_version(text, label, buffer.clone(), workspace, window, cx)
                })?
                .await?;
            let previous = this.update(cx, |this, _| this.comparison.replace(view.entity_id()))?;
            // A comparison can be the only tab with changes that are not saved yet.
            if let Some(previous) = previous
                && !buffer.read_with(cx, |buffer, _| buffer.is_dirty())
            {
                workspace.update_in(cx, |workspace, window, cx| {
                    for pane in workspace.panes().to_vec() {
                        pane.update(cx, |pane, cx| {
                            pane.remove_item(previous, false, false, window, cx)
                        });
                    }
                })?;
            }
            anyhow::Ok(())
        })
        .detach_and_notify_err(self.workspace.clone(), window, cx);
    }

    /// Puts the text of the version in the buffer. It is a normal change: it can be undone,
    /// and the user saves it.
    fn restore(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(version) = self.versions.get(index).cloned() else {
            return;
        };
        let (Some(read), Some(file)) = (self.read_version(&version, cx), self.file.clone()) else {
            return;
        };
        let workspace = self.workspace.clone();
        cx.spawn_in(window, async move |_, cx| {
            let (text, buffer) = read.await?;
            // The changed file must be visible: the change is not saved.
            workspace
                .update_in(cx, |workspace, window, cx| {
                    workspace.open_abs_path(
                        file.to_path_buf(),
                        workspace::OpenOptions {
                            focus: Some(false),
                            ..Default::default()
                        },
                        window,
                        cx,
                    )
                })?
                .await?;
            let diff = buffer.update(cx, |buffer, cx| buffer.diff(text, cx)).await;
            buffer.update(cx, |buffer, cx| {
                buffer.finalize_last_transaction();
                buffer.start_transaction();
                buffer.apply_diff(diff, cx);
                buffer.end_transaction(cx);
                buffer.finalize_last_transaction();
            });
            anyhow::Ok(())
        })
        .detach_and_notify_err(self.workspace.clone(), window, cx);
    }

    fn render_version(
        &self,
        index: usize,
        version: &Version,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors();
        let selected = index == self.selected;
        h_flex()
            .id(("version", index))
            .group("version")
            .h(ROW_HEIGHT)
            .flex_none()
            .mx(px(6.))
            .px(px(8.))
            .gap_2()
            .rounded(ui::card_radius(cx).map_or(px(4.), |_| px(8.)))
            .map(|this| {
                if selected {
                    this.bg(colors.ghost_element_selected)
                } else {
                    this.hover(|this| this.bg(colors.ghost_element_hover))
                }
            })
            .child(Label::new(clock(version)).size(LabelSize::Small))
            .child(
                Label::new(version.kind.label())
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            )
            .child(div().flex_1())
            .child(
                div().visible_on_hover("version").child(
                    IconButton::new(("restore-version", index), IconName::RotateCcw)
                        .icon_size(IconSize::Small)
                        .icon_color(Color::Muted)
                        .aria_label("Restore This Version")
                        .tooltip(Tooltip::text("Restore This Version"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.restore(index, window, cx);
                        })),
                ),
            )
            .child(
                Label::new(format_git_timestamp(
                    version.time.into(),
                    TimestampFormat::Relative,
                    cx,
                ))
                .size(LabelSize::Small)
                .color(Color::Muted),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.compare(index, window, cx)))
            .into_any_element()
    }

    fn render_day(day: String) -> AnyElement {
        h_flex()
            .h(ROW_HEIGHT)
            .flex_none()
            .px(px(14.))
            .gap_2()
            .child(
                Icon::new(IconName::HistoryRerun)
                    .size(IconSize::Small)
                    .color(Color::Muted),
            )
            .child(Label::new(day).size(LabelSize::Small))
            .into_any_element()
    }

    fn render_empty(&self, cx: &App) -> AnyElement {
        use settings::Settings as _;
        let recording = workspace::WorkspaceSettings::get_global(cx).local_history;
        let message = match &self.file {
            None => "Open a file to see its versions".into(),
            Some(_) if !recording => "Local history is turned off in the settings".into(),
            Some(_) => SharedString::from(format!(
                "No versions of {} yet. Each save adds one.",
                self.file_name()
            )),
        };
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .child(Label::new(message).color(Color::Muted))
            .into_any_element()
    }
}

/// The file of the active tab. A comparison has no single file, so it changes nothing.
fn active_file(workspace: &Workspace, cx: &App) -> Option<Arc<Path>> {
    let editor = workspace.active_item(cx)?.downcast::<Editor>()?;
    let buffer = editor.read(cx).buffer().read(cx).as_singleton()?;
    let file = buffer.read(cx).file()?.as_local()?;
    Some(file.abs_path(cx).into())
}

fn local_time(version: &Version) -> OffsetDateTime {
    OffsetDateTime::from(version.time)
        .to_offset(UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC))
}

fn clock(version: &Version) -> String {
    let (hour, minute, second) = local_time(version).to_hms();
    format!("{hour:02}:{minute:02}:{second:02}")
}

fn day_label(date: time::Date, today: time::Date) -> String {
    match (today - date).whole_days() {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        _ => format!("{} {} {}", date.day(), date.month(), date.year()),
    }
}

impl EventEmitter<EditorEvent> for LocalHistory {}

impl Focusable for LocalHistory {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for LocalHistory {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let today = OffsetDateTime::now_utc()
            .to_offset(UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC))
            .date();
        let mut rows = Vec::new();
        let mut day = None;
        for (index, version) in self.versions.iter().enumerate() {
            let date = local_time(version).date();
            if day.replace(date) != Some(date) {
                rows.push(Self::render_day(day_label(date, today)));
            }
            rows.push(self.render_version(index, version, cx));
        }
        let is_empty = rows.is_empty();
        v_flex()
            .key_context("LocalHistory")
            .track_focus(&self.focus_handle)
            .size_full()
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::confirm))
            .when(self.docked, |this| {
                this.child(
                    h_flex()
                        .h(px(36.))
                        .flex_none()
                        .px(px(14.))
                        .justify_between()
                        .child(
                            Label::new(match &self.file {
                                Some(_) => format!("Local History of {}", self.file_name()),
                                None => Self::PANEL_TITLE.to_string(),
                            })
                            .size(LabelSize::Small)
                            .weight(gpui::FontWeight::MEDIUM),
                        )
                        .child(item_panel_buttons::<Self>(self.workspace.clone())),
                )
            })
            .child(if is_empty {
                self.render_empty(cx)
            } else {
                v_flex()
                    .id("versions")
                    .flex_1()
                    .min_h_0()
                    .pb(px(6.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_handle)
                    .children(rows)
                    .into_any_element()
            })
            .vertical_scrollbar_for(&self.scroll_handle, window, cx)
    }
}

impl Item for LocalHistory {
    type Event = EditorEvent;

    fn tab_content_text(&self, _: usize, _: &App) -> SharedString {
        Self::PANEL_TITLE.into()
    }

    fn tab_icon(&self, _: &Window, _: &App) -> Option<Icon> {
        Some(Icon::new(Self::PANEL_ICON).color(Color::Muted))
    }

    fn to_item_events(_: &EditorEvent, _: &mut dyn FnMut(ItemEvent)) {}
}

impl DockedItem for LocalHistory {
    const PANEL_NAME: &'static str = "LocalHistoryPanel";
    const PANEL_TITLE: &'static str = "Local History";
    const PANEL_ICON: IconName = IconName::HistoryRerun;
    const PANEL_PRIORITY: u32 = 10;

    fn open_action() -> Box<dyn Action> {
        Box::new(Open)
    }

    fn create(
        workspace: &mut Workspace,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<Entity<Self>> {
        let file = active_file(workspace, cx);
        let project = workspace.project().clone();
        let workspace = cx.entity();
        Some(cx.new(|cx| Self::new(file, workspace, project, window, cx)))
    }

    fn set_docked(&mut self, docked: bool, _: &mut Window, cx: &mut Context<Self>) {
        self.docked = docked;
        cx.notify();
    }

    fn render_panel_header(
        _: &Entity<Self>,
        _: WeakEntity<Workspace>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<AnyElement> {
        None
    }

    fn shows_button(_: &App) -> bool {
        false
    }
}
