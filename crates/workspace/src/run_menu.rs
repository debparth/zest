use gpui::{Action, App, Entity, Focusable as _, WeakEntity, Window};
use ui::{ContextMenu, ContextMenuEntry, prelude::*};
use util::ResultExt as _;

use crate::Workspace;

const MAX_RECENT_TASKS: usize = 6;

/// The menu of the run selector: the tasks that ran last, then the commands to choose,
/// edit and debug. The title bar and the left bar of the floating layout share it.
pub fn run_menu(
    workspace: &WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<ContextMenu>> {
    let workspace = workspace.upgrade()?;
    let recent_tasks = workspace
        .read(cx)
        .project()
        .read(cx)
        .task_store()
        .read(cx)
        .task_inventory()
        .map(|inventory| {
            inventory
                .read(cx)
                .recent_tasks(MAX_RECENT_TASKS)
                .into_iter()
                .map(|task| (task.id.0.clone(), task.resolved_label.clone()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let focus_handle = workspace.read(cx).focus_handle(cx);
    // Looked up by name: a failed lookup logs and adds no entry.
    let debug = cx.build_action("debugger::Start", None).log_err();

    Some(ContextMenu::build(window, cx, |menu, _, _| {
        let mut menu = menu.context(focus_handle);
        if !recent_tasks.is_empty() {
            menu = menu.header("Run Again");
            for (id, label) in recent_tasks {
                // The task runs as its label says, not for the file that is open now.
                let rerun = zed_actions::Rerun {
                    task_id: Some(id),
                    ..Default::default()
                };
                menu = menu.item(
                    ContextMenuEntry::new(util::truncate_and_trailoff(&label, 48))
                        .icon(IconName::Terminal)
                        .icon_color(Color::Muted)
                        .handler(move |window, cx| {
                            window.dispatch_action(rerun.boxed_clone(), cx);
                        }),
                );
            }
            menu = menu.separator();
        }
        menu.action("Choose a Task…", Box::new(zed_actions::Spawn::modal()))
            .action("Edit tasks.json…", Box::new(zed_actions::OpenProjectTasks))
            .separator()
            .when_some(debug, |menu, debug| menu.action("Start Debugger", debug))
            .action(
                "Edit debug.json…",
                Box::new(zed_actions::OpenProjectDebugTasks),
            )
    }))
}
