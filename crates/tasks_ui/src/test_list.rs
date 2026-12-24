//! The Tests panel: the tests of the project by file, with their last result, and buttons
//! that run or debug them. It finds a test with the same queries as the editor's run buttons.

use std::{cmp::Reverse, ops::Range, sync::Arc, time::Duration};

use anyhow::{Context as _, Result};
use collections::{BTreeSet, HashMap, HashSet};
use editor::{Editor, EditorEvent};
use file_icons::FileIcons;
use futures::channel::oneshot;
use gpui::{
    Action, AnyElement, App, AppContext as _, AsyncApp, AsyncWindowContext, Context, Entity,
    EventEmitter, FocusHandle, Focusable, Render, ScrollStrategy, SharedString, Subscription, Task,
    UniformListScrollHandle, WeakEntity, Window, uniform_list,
};
use language::{
    Buffer, BufferSnapshot, Language, Rope, ToPoint as _, language_settings::LanguageSettings,
};
use menu::{Confirm, SelectChild, SelectNext, SelectParent, SelectPrevious};
use project::{Location, Project, ProjectPath, TaskSourceKind};
use task::{
    HideStrategy, ResolvedTask, RevealStrategy, RunnableTag, TaskContext, TaskVariables,
    VariableName,
};
use ui::{CommonAnimationExt as _, TintColor, Tooltip, WithScrollbar as _, prelude::*};
use util::{ResultExt as _, rel_path::RelPath};
use workspace::{
    Item, Workspace,
    item::ItemEvent,
    item_panel::{DockedItem, ItemPanel, item_panel_buttons},
    notifications::{
        NotificationId, NotifyTaskExt as _, simple_message_notification::MessageNotification,
    },
    tasks::ScheduledTaskResult,
};
use zed_actions::test_list::{Open, RunAll};

const ROW_HEIGHT: Pixels = px(28.);
const MAX_FILES: usize = 300;
const MAX_FILE_SIZE: u64 = 1024 * 1024;
/// Changes on disk come in groups, so the list waits for the end of a group.
const CHANGE_DELAY: Duration = Duration::from_millis(500);
const MESSAGE_TIME: Duration = Duration::from_secs(6);

/// Tags that start more than one test, or a test that has no name.
const GROUP_TAGS: &[&str] = &[
    "rust-mod-test",
    "rust-doc-test",
    "python-unittest-class",
    "python-pytest-class",
    "go-package-test",
];

pub(crate) fn register(workspace: &mut Workspace) {
    workspace.register_action(|workspace, _: &Open, window, cx| {
        open(workspace, window, cx);
    });
    workspace.register_action(|workspace, _: &RunAll, window, cx| {
        if let Some(view) = open(workspace, window, cx) {
            // The list can start a task only after this update of the workspace.
            window.defer(cx, move |window, cx| {
                view.update(cx, |view, cx| view.run_all(window, cx))
            });
        }
    });
}

fn open(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<Entity<TestList>> {
    if let Some(view) = ItemPanel::<TestList>::open(workspace, None, window, cx) {
        return Some(view);
    }
    // The classic layout shows it as a tab.
    if let Some(existing) = workspace.item_of_type::<TestList>(cx) {
        workspace.activate_item(&existing, true, true, window, cx);
        return Some(existing);
    }
    let view = TestList::create(workspace, window, cx)?;
    workspace.add_item_to_active_pane(Box::new(view.clone()), None, true, window, cx);
    Some(view)
}

pub fn add_panel(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    ItemPanel::<TestList>::add_to(workspace, window, cx);
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct TestId {
    path: ProjectPath,
    /// The class or the outer test that contains the test.
    group: Option<SharedString>,
    name: SharedString,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum TestStatus {
    Running,
    Passed,
    Failed,
    /// The test did not start, and this is the reason.
    NotStarted(SharedString),
}

struct TestFile {
    path: ProjectPath,
    tests: Vec<TestId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    File(usize),
    Test(usize, usize),
}

/// A test in the text of a file.
struct FoundTest {
    group: Option<SharedString>,
    name: SharedString,
    range: Range<usize>,
    tags: Vec<RunnableTag>,
    language: Arc<Language>,
    captures: HashMap<String, String>,
}

/// All that is necessary to run or debug one test.
struct ResolvedTest {
    kind: TaskSourceKind,
    task: ResolvedTask,
    context: TaskContext,
    buffer: Entity<Buffer>,
    language: Arc<Language>,
}

pub struct TestList {
    workspace: WeakEntity<Workspace>,
    project: Entity<Project>,
    focus_handle: FocusHandle,
    files: Vec<TestFile>,
    collapsed: HashSet<ProjectPath>,
    statuses: HashMap<TestId, TestStatus>,
    selected: usize,
    scroll_handle: UniformListScrollHandle,
    docked: bool,
    scanning: bool,
    /// Whether the project has more test files than the list shows.
    truncated: bool,
    run_after_scan: bool,
    scan_task: Task<()>,
    changed: BTreeSet<ProjectPath>,
    change_task: Task<()>,
    run_task: Option<Task<()>>,
    _subscription: Subscription,
}

impl TestList {
    fn new(
        workspace: WeakEntity<Workspace>,
        project: Entity<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _subscription =
            cx.subscribe_in(&project, window, |this, _, event, window, cx| match event {
                project::Event::WorktreeUpdatedEntries(worktree_id, changes) => {
                    let changes = changes
                        .iter()
                        .filter(|(path, _, _)| may_have_tests(path))
                        .map(|(path, _, _)| ProjectPath {
                            worktree_id: *worktree_id,
                            path: path.clone(),
                        });
                    this.changed.extend(changes);
                    if !this.changed.is_empty() {
                        this.scan_changed(cx);
                    }
                }
                project::Event::WorktreeAdded(_) | project::Event::WorktreeRemoved(_) => {
                    this.scan(window, cx)
                }
                _ => {}
            });
        let mut this = Self {
            workspace,
            project,
            focus_handle: cx.focus_handle(),
            files: Vec::new(),
            collapsed: HashSet::default(),
            statuses: HashMap::default(),
            selected: 0,
            scroll_handle: UniformListScrollHandle::new(),
            docked: false,
            scanning: false,
            truncated: false,
            run_after_scan: false,
            scan_task: Task::ready(()),
            changed: BTreeSet::default(),
            change_task: Task::ready(()),
            run_task: None,
            _subscription,
        };
        this.scan(window, cx);
        this
    }

    /// Reads the whole project again.
    fn scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scanning = true;
        cx.notify();
        let project = self.project.clone();
        self.scan_task = cx.spawn_in(window, async move |this, cx| {
            let ready = project.read_with(cx, |project, cx| {
                project
                    .visible_worktrees(cx)
                    .filter_map(|worktree| Some(worktree.read(cx).as_local()?.scan_complete()))
                    .collect::<Vec<_>>()
            });
            futures::future::join_all(ready).await;

            let paths = project_files(&project, cx).await;
            let mut found = HashSet::default();
            let mut truncated = false;
            for path in paths {
                if found.len() == MAX_FILES {
                    truncated = true;
                    break;
                }
                let tests = tests_of_file(&project, &path, cx).await.log_err();
                let tests = tests.unwrap_or_default();
                if !tests.is_empty() {
                    found.insert(path.clone());
                }
                if this
                    .update(cx, |this, cx| this.set_tests(path, tests, cx))
                    .is_err()
                {
                    return;
                }
            }
            this.update_in(cx, |this, window, cx| {
                this.files.retain(|file| found.contains(&file.path));
                this.scanning = false;
                this.truncated = truncated;
                this.select(this.selected, cx);
                if std::mem::take(&mut this.run_after_scan) {
                    this.run_all(window, cx);
                }
            })
            .ok();
        });
    }

    fn scan_changed(&mut self, cx: &mut Context<Self>) {
        let project = self.project.clone();
        self.change_task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CHANGE_DELAY).await;
            loop {
                let Ok(Some(path)) = this.update(cx, |this, _| {
                    // The scan of the whole project reads these files too.
                    if this.scanning {
                        this.changed.clear();
                    }
                    this.changed.pop_first()
                }) else {
                    return;
                };
                // A deleted file cannot be read: it has no tests.
                let tests = tests_of_file(&project, &path, cx).await.unwrap_or_default();
                if this
                    .update(cx, |this, cx| {
                        let known = this.files.iter().any(|file| file.path == path);
                        if known || this.files.len() < MAX_FILES {
                            this.set_tests(path, tests, cx)
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
        });
    }

    fn set_tests(&mut self, path: ProjectPath, tests: Vec<TestId>, cx: &mut Context<Self>) {
        match self.files.binary_search_by(|file| file.path.cmp(&path)) {
            Ok(index) if tests.is_empty() => {
                self.files.remove(index);
            }
            Ok(index) if self.files[index].tests == tests => return,
            Ok(index) => self.files[index].tests = tests,
            Err(_) if tests.is_empty() => return,
            Err(index) => self.files.insert(index, TestFile { path, tests }),
        }
        cx.notify();
    }

    fn test_count(&self) -> usize {
        self.files.iter().map(|file| file.tests.len()).sum()
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for (file_index, file) in self.files.iter().enumerate() {
            rows.push(Row::File(file_index));
            if !self.collapsed.contains(&file.path) {
                rows.extend((0..file.tests.len()).map(|test| Row::Test(file_index, test)));
            }
        }
        rows
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index.min(self.rows().len().saturating_sub(1));
        self.scroll_handle
            .scroll_to_item(self.selected, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.selected + 1, cx);
    }

    fn select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.selected.saturating_sub(1), cx);
    }

    fn select_child(&mut self, _: &SelectChild, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(Row::File(file)) = self.rows().get(self.selected) {
            self.collapsed.remove(&self.files[*file].path);
            cx.notify();
        }
    }

    fn select_parent(&mut self, _: &SelectParent, _: &mut Window, cx: &mut Context<Self>) {
        let rows = self.rows();
        match rows.get(self.selected) {
            Some(Row::File(file)) => {
                self.collapsed.insert(self.files[*file].path.clone());
                cx.notify();
            }
            Some(Row::Test(file, _)) => {
                let header = rows.iter().position(|row| *row == Row::File(*file));
                self.select(header.unwrap_or(0), cx);
            }
            None => {}
        }
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.activate(self.selected, window, cx);
    }

    /// Opens a test in the editor, or opens and closes the group of a file.
    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.select(index, cx);
        match self.rows().get(index) {
            Some(Row::File(file)) => {
                let path = self.files[*file].path.clone();
                if !self.collapsed.remove(&path) {
                    self.collapsed.insert(path);
                }
                cx.notify();
            }
            Some(Row::Test(file, test)) => {
                let id = self.files[*file].tests[*test].clone();
                self.show_test(id, window, cx);
            }
            None => {}
        }
    }

    fn show_test(&mut self, id: TestId, window: &mut Window, cx: &mut Context<Self>) {
        let project = self.project.clone();
        let workspace = self.workspace.clone();
        cx.spawn_in(window, async move |_, cx| {
            let item = workspace
                .update_in(cx, |workspace, window, cx| {
                    workspace.open_path(id.path.clone(), None, true, window, cx)
                })?
                .await?;
            let editor = item.downcast::<Editor>().context("not a text file")?;
            let (buffer, test) = find_test(&project, &id, cx).await?;
            let position = buffer.read_with(cx, |buffer, _| test.range.start.to_point(buffer));
            editor.update_in(cx, |editor, window, cx| {
                editor.go_to_singleton_buffer_point(position, window, cx)
            })
        })
        .detach_and_notify_err(self.workspace.clone(), window, cx);
    }

    fn run_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.scanning {
            self.run_after_scan = true;
            return;
        }
        let tests = self.files.iter().flat_map(|file| file.tests.clone());
        self.run(tests.collect(), window, cx);
    }

    /// Runs the tests one after the other, so that each of them gets its own result.
    fn run(&mut self, tests: Vec<TestId>, window: &mut Window, cx: &mut Context<Self>) {
        if tests.is_empty() || self.run_task.is_some() {
            return;
        }
        let project = self.project.clone();
        let workspace = self.workspace.clone();
        // The terminals of a long run would fill the panel: only those of failed tests stay.
        let hide = if tests.len() > 1 {
            HideStrategy::OnSuccess
        } else {
            HideStrategy::Never
        };
        self.run_task = Some(cx.spawn_in(window, async move |this, cx| {
            let (mut passed, mut failed, mut not_started) = (0, 0, 0);
            for id in tests {
                let running = this.update(cx, |this, cx| {
                    this.statuses.insert(id.clone(), TestStatus::Running);
                    cx.notify();
                });
                if running.is_err() {
                    return;
                }
                let result = run_test(&project, &workspace, &id, hide, cx).await;
                let status = match result {
                    Ok(ScheduledTaskResult::Success) => {
                        passed += 1;
                        TestStatus::Passed
                    }
                    Ok(_) => {
                        failed += 1;
                        TestStatus::Failed
                    }
                    Err(error) => {
                        not_started += 1;
                        TestStatus::NotStarted(format!("{error:#}").into())
                    }
                };
                this.update(cx, |this, cx| {
                    this.statuses.insert(id, status);
                    cx.notify();
                })
                .ok();
            }
            this.update(cx, |this, cx| {
                this.run_task = None;
                cx.notify();
            })
            .ok();
            workspace
                .update(cx, |workspace, cx| {
                    show_result(workspace, passed, failed, not_started, cx)
                })
                .ok();
        }));
        cx.notify();
    }

    /// The test that runs now continues to its end, but no other test starts.
    fn stop(&mut self, cx: &mut Context<Self>) {
        self.run_task = None;
        self.statuses
            .retain(|_, status| *status != TestStatus::Running);
        cx.notify();
    }

    fn debug(&mut self, id: TestId, window: &mut Window, cx: &mut Context<Self>) {
        let project = self.project.clone();
        let workspace = self.workspace.clone();
        cx.spawn_in(window, async move |_, cx| {
            let test = resolve_test(&project, &id, cx).await?;
            let scenario = cx
                .update(|_, cx| {
                    let adapter = LanguageSettings::for_buffer(test.buffer.read(cx), cx)
                        .debuggers
                        .first()
                        .map(SharedString::from)
                        .or_else(|| {
                            test.language
                                .config()
                                .debuggers
                                .first()
                                .map(SharedString::from)
                        })?;
                    let dap_store = project.read(cx).dap_store();
                    Some(dap_store.update(cx, |dap_store, cx| {
                        dap_store.debug_scenario_for_build_task(
                            test.task.original_task().clone(),
                            adapter.into(),
                            test.task.display_label().to_owned().into(),
                            cx,
                        )
                    }))
                })?
                .context("No debugger is set up for this language")?
                .await
                .context("No debugger can start this test")?;
            let worktree_id = id.path.worktree_id;
            workspace.update_in(cx, |workspace, window, cx| {
                workspace.start_debug_session(
                    scenario,
                    test.context.into(),
                    Some(test.buffer),
                    Some(worktree_id),
                    window,
                    cx,
                )
            })
        })
        .detach_and_notify_err(self.workspace.clone(), window, cx);
    }

    fn render_row(&self, index: usize, row: Row, cx: &mut Context<Self>) -> AnyElement {
        let selected = index == self.selected;
        let tests: Vec<TestId> = match row {
            Row::File(file) => self.files[file].tests.clone(),
            Row::Test(file, test) => vec![self.files[file].tests[test].clone()],
        };
        let content = match row {
            Row::File(file) => {
                let file = &self.files[file];
                let count = file.tests.len();
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(
                        Icon::new(if self.collapsed.contains(&file.path) {
                            IconName::ChevronRight
                        } else {
                            IconName::ChevronDown
                        })
                        .size(IconSize::XSmall)
                        .color(Color::Muted),
                    )
                    .children(
                        FileIcons::get_icon(file.path.path.as_std_path(), cx).map(|icon| {
                            Icon::from_path(icon)
                                .size(IconSize::Small)
                                .color(Color::Muted)
                        }),
                    )
                    .child(
                        Label::new(file.path.path.file_name().unwrap_or_default().to_string())
                            .size(LabelSize::Small),
                    )
                    .children(
                        file.path
                            .path
                            .parent()
                            .filter(|folder| !folder.is_empty())
                            .map(|folder| {
                                Label::new(folder.as_unix_str().to_string())
                                    .size(LabelSize::Small)
                                    .color(Color::Muted)
                                    .truncate()
                            }),
                    )
                    .child(div().flex_1())
                    .child(self.render_row_buttons(index, &tests, cx))
                    .child(
                        Label::new(match count {
                            1 => "1 test".to_string(),
                            _ => format!("{count} tests"),
                        })
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                    )
            }
            Row::Test(file, test) => {
                let id = &self.files[file].tests[test];
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .pl(px(20.))
                    .gap_2()
                    .child(match self.statuses.get(id) {
                        Some(TestStatus::Running) => Icon::new(IconName::LoadCircle)
                            .size(IconSize::Small)
                            .color(Color::Accent)
                            .with_rotate_animation(2)
                            .into_any_element(),
                        Some(TestStatus::Passed) => Icon::new(IconName::TodoComplete)
                            .size(IconSize::Small)
                            .color(Color::Success)
                            .into_any_element(),
                        Some(TestStatus::Failed) => Icon::new(IconName::XCircle)
                            .size(IconSize::Small)
                            .color(Color::Error)
                            .into_any_element(),
                        Some(TestStatus::NotStarted(_)) => Icon::new(IconName::Warning)
                            .size(IconSize::Small)
                            .color(Color::Warning)
                            .into_any_element(),
                        None => Icon::new(IconName::Circle)
                            .size(IconSize::Small)
                            .color(Color::Muted)
                            .into_any_element(),
                    })
                    .child(
                        Label::new(id.name.clone())
                            .size(LabelSize::Small)
                            .truncate(),
                    )
                    .children(id.group.clone().map(|group| {
                        Label::new(group)
                            .size(LabelSize::Small)
                            .color(Color::Muted)
                            .truncate()
                    }))
                    .when_some(self.statuses.get(id), |this, status| match status {
                        TestStatus::NotStarted(reason) => this.child(
                            Label::new(reason.clone())
                                .size(LabelSize::Small)
                                .color(Color::Warning)
                                .truncate(),
                        ),
                        _ => this,
                    })
                    .child(div().flex_1())
                    .child(self.render_row_buttons(index, &tests, cx))
            }
        };
        let colors = cx.theme().colors();
        div()
            .h(ROW_HEIGHT)
            .w_full()
            .px(px(6.))
            .child(
                content
                    .id(("test-row", index))
                    .group("test-row")
                    .size_full()
                    .px(px(8.))
                    .rounded(ui::card_radius(cx).map_or(px(4.), |_| px(8.)))
                    .map(|this| {
                        if selected {
                            this.bg(colors.ghost_element_selected)
                        } else {
                            this.hover(|this| this.bg(colors.ghost_element_hover))
                        }
                    })
                    .when(matches!(row, Row::Test(..)), |this| this.pl(px(28.)))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.activate(index, window, cx)),
                    ),
            )
            .into_any_element()
    }

    fn render_row_buttons(
        &self,
        index: usize,
        tests: &[TestId],
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tests = tests.to_vec();
        let run_label = if tests.len() > 1 {
            "Run Tests"
        } else {
            "Run Test"
        };
        let single = (tests.len() == 1).then(|| tests[0].clone());
        h_flex()
            .flex_none()
            .gap_0p5()
            .visible_on_hover("test-row")
            .child(
                IconButton::new(("run-test", index), IconName::PlayFilled)
                    .icon_size(IconSize::XSmall)
                    .icon_color(Color::Success)
                    .disabled(self.run_task.is_some())
                    .aria_label(run_label)
                    .tooltip(Tooltip::text(run_label))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.run(tests.clone(), window, cx);
                    })),
            )
            .children(single.map(|id| {
                IconButton::new(("debug-test", index), IconName::Debug)
                    .icon_size(IconSize::XSmall)
                    .icon_color(Color::Muted)
                    .aria_label("Debug Test")
                    .tooltip(Tooltip::text("Debug Test"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.debug(id.clone(), window, cx);
                    }))
            }))
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let count = self.test_count();
        let running = self.run_task.is_some();
        h_flex()
            .h(px(40.))
            .flex_none()
            .pl(px(14.))
            .pr_2()
            .gap_2()
            .child(
                Label::new(Self::PANEL_TITLE)
                    .size(LabelSize::Small)
                    .weight(gpui::FontWeight::MEDIUM),
            )
            .child(
                h_flex()
                    .h(px(18.))
                    .px(px(6.))
                    .rounded(px(6.))
                    .bg(cx.theme().colors().element_background)
                    .child(
                        Label::new(count.to_string())
                            .size(LabelSize::XSmall)
                            .color(Color::Muted),
                    ),
            )
            .when(self.truncated, |this| {
                this.child(
                    Label::new(format!("First {MAX_FILES} test files"))
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                )
            })
            .child(div().flex_1())
            .child(
                Button::new("run-all-tests", if running { "Stop" } else { "Run All" })
                    .label_size(LabelSize::Small)
                    .style(ButtonStyle::Tinted(TintColor::Accent))
                    .start_icon(
                        Icon::new(if running {
                            IconName::Stop
                        } else {
                            IconName::PlayFilled
                        })
                        .size(IconSize::XSmall)
                        .color(Color::Accent),
                    )
                    .disabled(count == 0)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if running {
                            this.stop(cx)
                        } else {
                            this.run_all(window, cx)
                        }
                    })),
            )
            .child(
                IconButton::new("refresh-tests", IconName::RotateCw)
                    .icon_size(IconSize::Small)
                    .icon_color(Color::Muted)
                    .disabled(self.scanning)
                    .aria_label("Find Tests Again")
                    .tooltip(Tooltip::text("Find Tests Again"))
                    .on_click(cx.listener(|this, _, window, cx| this.scan(window, cx))),
            )
            .when(self.docked, |this| {
                this.child(item_panel_buttons::<Self>(self.workspace.clone()))
            })
    }
}

/// Such as "2 tests failed, 1 passed".
fn result_message(passed: usize, failed: usize, not_started: usize) -> String {
    let mut message = String::new();
    for (count, result) in [
        (failed, "failed"),
        (not_started, "did not start"),
        (passed, "passed"),
    ] {
        if count == 0 {
            continue;
        }
        message += &match (message.is_empty(), count) {
            (true, 1) => format!("1 test {result}"),
            (true, _) => format!("{count} tests {result}"),
            (false, _) => format!(", {count} {result}"),
        };
    }
    message
}

fn show_result(
    workspace: &mut Workspace,
    passed: usize,
    failed: usize,
    not_started: usize,
    cx: &mut Context<Workspace>,
) {
    let message = result_message(passed, failed, not_started);
    let id = NotificationId::unique::<TestList>();
    workspace.show_notification(id.clone(), cx, |cx| {
        cx.new(|cx| {
            let notification =
                MessageNotification::new("Tests finished", cx).secondary_content(message);
            if failed == 0 && not_started > 0 {
                notification.content_icon(IconName::Warning, Color::Warning)
            } else if failed == 0 {
                notification.content_icon(IconName::Check, Color::Success)
            } else {
                notification
                    .content_icon(IconName::XCircle, Color::Error)
                    .primary_message("Show Output")
                    .primary_on_click(|window, cx| {
                        // `terminal_view` is not a dependency of this crate.
                        if let Some(action) = cx
                            .build_action("terminal_panel::ToggleFocus", None)
                            .log_err()
                        {
                            window.dispatch_action(action, cx);
                        }
                        cx.emit(gpui::DismissEvent);
                    })
            }
        })
    });
    if failed == 0 && not_started == 0 {
        cx.spawn(async move |workspace, cx| {
            cx.background_executor().timer(MESSAGE_TIME).await;
            workspace
                .update(cx, |workspace, cx| workspace.dismiss_notification(&id, cx))
                .ok();
        })
        .detach();
    }
}

/// Whether a file with this name can have tests. A Rust file has them next to the code, so
/// its text decides.
fn may_have_tests(path: &RelPath) -> bool {
    path.extension() == Some("rs") || is_test_file(path)
}

fn is_test_file(path: &RelPath) -> bool {
    const ENDINGS: &[&str] = &[
        "_test", "_tests", "_spec", ".test", ".spec", "-test", "Test", "Tests", "Spec",
    ];
    let Some((stem, _)) = path.file_name().and_then(|name| name.rsplit_once('.')) else {
        return false;
    };
    stem.starts_with("test_")
        || matches!(stem, "test" | "tests")
        || ENDINGS.iter().any(|ending| stem.ends_with(ending))
        || path.components().any(|folder| folder == "__tests__")
}

fn has_rust_tests(text: &str) -> bool {
    text.contains("test]") || text.contains("test(")
}

/// The files of the project that can have tests, in the order of the list.
async fn project_files(project: &Entity<Project>, cx: &mut AsyncApp) -> Vec<ProjectPath> {
    let snapshots = project.read_with(cx, |project, cx| {
        project
            .visible_worktrees(cx)
            .map(|worktree| worktree.read(cx).snapshot())
            .collect::<Vec<_>>()
    });
    cx.background_spawn(async move {
        let mut paths = snapshots
            .iter()
            .flat_map(|snapshot| {
                snapshot
                    .files(false, 0)
                    .filter(|entry| {
                        !entry.is_external
                            && !entry.is_private
                            && entry.size <= MAX_FILE_SIZE
                            && may_have_tests(&entry.path)
                    })
                    .map(|entry| ProjectPath {
                        worktree_id: snapshot.id(),
                        path: entry.path.clone(),
                    })
            })
            .collect::<Vec<_>>();
        paths.sort();
        paths
    })
    .await
}

/// Reads the tests of a file without an open buffer, which would also cost memory.
async fn tests_of_file(
    project: &Entity<Project>,
    path: &ProjectPath,
    cx: &mut AsyncApp,
) -> Result<Vec<TestId>> {
    let local = project.read_with(cx, |project, cx| {
        let abs_path = project.absolute_path(path, cx)?;
        project.is_local().then(|| (project.fs().clone(), abs_path))
    });
    let text = match local {
        Some((fs, abs_path)) => {
            cx.background_spawn(async move { fs.load(&abs_path).await })
                .await?
        }
        None => {
            let buffer = project
                .update(cx, |project, cx| project.open_buffer(path.clone(), cx))
                .await?;
            buffer.read_with(cx, |buffer, _| buffer.text())
        }
    };
    if path.path.extension() == Some("rs") && !has_rust_tests(&text) {
        return Ok(Vec::new());
    }
    let Some(snapshot) = parse(project, path, text.as_str().into(), cx).await else {
        return Ok(Vec::new());
    };
    let path = path.clone();
    Ok(cx
        .background_spawn(async move {
            let mut known = HashSet::default();
            find_tests(&snapshot)
                .into_iter()
                .map(|test| TestId {
                    path: path.clone(),
                    group: test.group,
                    name: test.name,
                })
                .filter(|id| known.insert(id.clone()))
                .collect()
        })
        .await)
}

/// `None` when there is no language for the file.
async fn parse(
    project: &Entity<Project>,
    path: &ProjectPath,
    text: Rope,
    cx: &mut AsyncApp,
) -> Option<BufferSnapshot> {
    let languages = project.read_with(cx, |project, _| project.languages().clone());
    let language = languages
        .load_language_for_file_path(path.path.as_std_path())
        .await
        .ok()?;
    let snapshot =
        cx.update(|cx| Buffer::build_snapshot(text, Some(language), Some(languages), None, cx));
    Some(cx.background_spawn(snapshot).await)
}

/// The tests in the order of the text.
fn find_tests(snapshot: &BufferSnapshot) -> Vec<FoundTest> {
    let mut by_range: HashMap<Range<usize>, (Range<usize>, FoundTest)> = HashMap::default();
    for runnable in snapshot.runnable_ranges(0..snapshot.len()) {
        let tags = runnable
            .runnable
            .tags
            .iter()
            .filter(|tag| tag.0.contains("test") && !GROUP_TAGS.contains(&tag.0.as_ref()))
            .cloned()
            .collect::<Vec<_>>();
        if tags.is_empty() {
            continue;
        }
        // One test can agree with two patterns, such as those of unittest and pytest.
        let (_, test) = by_range
            .entry(runnable.run_range.clone())
            .or_insert_with(|| {
                let name = snapshot
                    .text_for_range(runnable.run_range.clone())
                    .collect::<String>();
                let test = FoundTest {
                    group: None,
                    name: name.trim_matches(['"', '\'', '`']).to_string().into(),
                    range: runnable.run_range.clone(),
                    tags: Vec::new(),
                    language: runnable.runnable.language.clone(),
                    captures: HashMap::default(),
                };
                (runnable.full_range.clone(), test)
            });
        test.tags.extend(tags);
        test.captures.extend(runnable.extra_captures);
    }

    let mut tests = by_range.into_values().collect::<Vec<_>>();
    tests.sort_by_key(|(full, test)| (full.start, Reverse(full.end), test.range.start));

    let mut outer: Vec<usize> = Vec::new();
    let mut has_inner = HashSet::default();
    for index in 0..tests.len() {
        let full = tests[index].0.clone();
        while outer
            .last()
            .is_some_and(|last| tests[*last].0.end < full.end)
        {
            outer.pop();
        }
        let class = ["_unittest_class_name", "_pytest_class_name", "_suite_name"]
            .iter()
            .find_map(|capture| tests[index].1.captures.get(*capture))
            .map(|class| SharedString::from(class.clone()));
        let outer_test = outer.last().copied().filter(|last| tests[*last].0 != full);
        has_inner.extend(outer_test);
        tests[index].1.group = class.or_else(|| Some(tests[outer_test?].1.name.clone()));
        outer.push(index);
    }
    let mut tests = tests
        .into_iter()
        .enumerate()
        // In JavaScript a `describe` block has the same tag as a test.
        .filter(|(index, (_, test))| {
            !(has_inner.contains(index) && test.tags.iter().any(|tag| tag.0 == "js-test"))
        })
        .map(|(_, (_, test))| test)
        .collect::<Vec<_>>();
    // The full range of a method can be that of its class.
    tests.sort_by_key(|test| test.range.start);
    tests
}

/// Finds the test in the text as it is now, because the file can have changed.
async fn find_test(
    project: &Entity<Project>,
    id: &TestId,
    cx: &mut AsyncApp,
) -> Result<(Entity<Buffer>, FoundTest)> {
    let buffer = project
        .update(cx, |project, cx| project.open_buffer(id.path.clone(), cx))
        .await?;
    let text = buffer.read_with(cx, |buffer, _| buffer.as_rope().clone());
    let snapshot = parse(project, &id.path, text, cx)
        .await
        .context("no language for this file")?;
    let test = find_tests(&snapshot)
        .into_iter()
        .find(|test| test.name == id.name && test.group == id.group)
        .with_context(|| format!("{} is not in the file any more", id.name))?;
    Ok((buffer, test))
}

async fn resolve_test(
    project: &Entity<Project>,
    id: &TestId,
    cx: &mut AsyncApp,
) -> Result<ResolvedTest> {
    let (buffer, test) = find_test(project, id, cx).await?;
    // The variables of the task come from the language of the buffer, and a buffer that was
    // opened a moment ago can be without one.
    buffer.update(cx, |buffer, cx| {
        let has_language = buffer
            .language()
            .is_some_and(|language| language.name() == test.language.name());
        if !has_language {
            buffer.set_language(Some(test.language.clone()), cx);
        }
    });
    let templates = cx
        .update(|cx| {
            let buffer_id = buffer.read(cx).remote_id();
            Editor::list_tasks(project, buffer_id, &test.language, cx)
        })
        .await;
    let mut templates = Editor::templates_with_tags(&templates, &test.tags);
    // Some languages also give a task for the full file, which can fail because of another test.
    let symbol = VariableName::Symbol.template_value();
    templates.sort_by_key(|(_, template)| !template.label.contains(&symbol));

    let mut variables = TaskVariables::default();
    for (name, value) in test.captures {
        variables.insert(VariableName::Custom(name.into()), value);
    }
    let position = buffer.read_with(cx, |buffer, _| buffer.anchor_before(test.range.start));
    let location = Location {
        buffer: buffer.clone(),
        range: position..position,
    };
    let context = project
        .update(cx, |project, cx| {
            project.task_store().update(cx, |store, cx| {
                store.task_context_for_location(variables, location, cx)
            })
        })
        .await?
        .context("the test has no task context")?;
    let (kind, task) = templates
        .into_iter()
        .find_map(|(kind, template)| {
            let task = template.resolve_task(&kind.to_id_base(), &context)?;
            Some((kind, task))
        })
        .context("No test runner found")?;
    Ok(ResolvedTest {
        kind,
        task,
        context,
        buffer,
        language: test.language,
    })
}

async fn run_test(
    project: &Entity<Project>,
    workspace: &WeakEntity<Workspace>,
    id: &TestId,
    hide: HideStrategy,
    cx: &mut AsyncWindowContext,
) -> Result<ScheduledTaskResult> {
    let mut test = resolve_test(project, id, cx).await?;
    // The list stays in view: it shows the result.
    test.task.resolved.reveal = RevealStrategy::Never;
    test.task.resolved.hide = hide;
    let (sender, receiver) = oneshot::channel();
    workspace.update_in(cx, |workspace, window, cx| {
        workspace.schedule_resolved_task_with_completion(
            test.kind,
            test.task,
            false,
            |result, _| {
                sender.send(result).ok();
            },
            window,
            cx,
        )
    })?;
    receiver
        .await
        .context("the terminal did not start the test")
}

impl EventEmitter<EditorEvent> for TestList {}

impl Focusable for TestList {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TestList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row_count = self.rows().len();
        v_flex()
            .key_context("TestList menu")
            .track_focus(&self.focus_handle)
            .size_full()
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::select_child))
            .on_action(cx.listener(Self::select_parent))
            .on_action(cx.listener(Self::confirm))
            .child(self.render_header(cx))
            .child(if row_count == 0 {
                v_flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .child(
                        Label::new(if self.scanning {
                            "Looking for tests…"
                        } else {
                            "No tests found in this project"
                        })
                        .color(Color::Muted),
                    )
                    .into_any_element()
            } else {
                uniform_list(
                    "tests",
                    row_count,
                    cx.processor(|this, range: Range<usize>, _, cx| {
                        let rows = this.rows();
                        range
                            .filter_map(|index| Some(this.render_row(index, *rows.get(index)?, cx)))
                            .collect()
                    }),
                )
                .flex_1()
                .min_h_0()
                .pb(px(6.))
                .track_scroll(&self.scroll_handle)
                .into_any_element()
            })
            .vertical_scrollbar_for(&self.scroll_handle, window, cx)
    }
}

impl Item for TestList {
    type Event = EditorEvent;

    fn tab_content_text(&self, _: usize, _: &App) -> SharedString {
        Self::PANEL_TITLE.into()
    }

    fn tab_icon(&self, _: &Window, _: &App) -> Option<Icon> {
        Some(Icon::new(Self::PANEL_ICON).color(Color::Muted))
    }

    fn to_item_events(_: &EditorEvent, _: &mut dyn FnMut(ItemEvent)) {}
}

impl DockedItem for TestList {
    const PANEL_NAME: &'static str = "TestListPanel";
    const PANEL_TITLE: &'static str = "Tests";
    const PANEL_ICON: IconName = IconName::ListTodo;
    const PANEL_PRIORITY: u32 = 11;

    fn open_action() -> Box<dyn Action> {
        Box::new(Open)
    }

    fn create(
        workspace: &mut Workspace,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<Entity<Self>> {
        let project = workspace.project().clone();
        let workspace = cx.weak_entity();
        Some(cx.new(|cx| Self::new(workspace, project, window, cx)))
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

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use util::rel_path::rel_path;

    #[test]
    fn test_names_of_test_files() {
        for path in [
            "tests/test_orbit.py",
            "orbit_test.go",
            "tests/orbit.test.js",
            "src/__tests__/orbit.tsx",
            "OrbitTest.java",
            "app/tests.py",
        ] {
            assert!(is_test_file(rel_path(path)), "{path}");
        }
        for path in [
            "src/orbit.py",
            "latest.py",
            "contest.js",
            "test_data",
            "src/lib.rs",
        ] {
            assert!(!is_test_file(rel_path(path)), "{path}");
        }
        assert!(may_have_tests(rel_path("src/lib.rs")));
    }

    async fn names(
        language: &'static str,
        grammar: tree_sitter::Language,
        text: &str,
        cx: &mut TestAppContext,
    ) -> Vec<(String, Option<String>)> {
        let language = languages::language(language, grammar);
        let snapshot = cx
            .update(|cx| Buffer::build_snapshot(text.into(), Some(language), None, None, cx))
            .await;
        find_tests(&snapshot)
            .into_iter()
            .map(|test| {
                (
                    test.name.to_string(),
                    test.group.map(|group| group.to_string()),
                )
            })
            .collect()
    }

    #[gpui::test]
    async fn test_finds_tests_and_their_groups(cx: &mut TestAppContext) {
        let found = names(
            "typescript",
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            r#"
            test("alone", () => {});
            describe("orbit", () => {
                it("two bodies attract", () => {});
                it("energy is kept", () => {});
            });
            "#,
            cx,
        )
        .await;
        let group = Some("orbit".to_string());
        assert_eq!(
            found,
            [
                ("alone".to_string(), None),
                ("two bodies attract".to_string(), group.clone()),
                ("energy is kept".to_string(), group),
            ]
        );

        let found = names(
            "rust",
            tree_sitter_rust::LANGUAGE.into(),
            r#"
            fn main() {}

            #[cfg(test)]
            mod tests {
                #[test]
                fn test_distance() {}

                fn helper() {}
            }
            "#,
            cx,
        )
        .await;
        assert_eq!(found, [("test_distance".to_string(), None)]);
    }

    #[gpui::test]
    async fn test_python_methods_are_in_the_order_of_the_text(cx: &mut TestAppContext) {
        let found = names(
            "python",
            tree_sitter_python::LANGUAGE.into(),
            r#"
class TestOrbit:
    def test_distance(self):
        pass

    def test_time_moves(self):
        pass

    def test_energy(self):
        pass
"#,
            cx,
        )
        .await;
        let names = found.iter().map(|(name, _)| name.as_str());
        assert_eq!(
            names.collect::<Vec<_>>(),
            ["test_distance", "test_time_moves", "test_energy"]
        );
    }

    #[test]
    fn test_result_messages() {
        assert_eq!(result_message(1, 0, 0), "1 test passed");
        assert_eq!(result_message(3, 2, 0), "2 tests failed, 3 passed");
        assert_eq!(result_message(2, 0, 1), "1 test did not start, 2 passed");
    }
}
