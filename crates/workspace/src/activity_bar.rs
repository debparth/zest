use gpui::{Action, Context, Entity, IntoElement, Render, WeakEntity, Window, div, px};
use settings::PanelButtonsLocation;
use ui::{Tooltip, prelude::*};
use util::ResultExt as _;

use crate::{
    LeftBarSize, Workspace,
    dock::{Dock, PanelButtons},
};

/// The bar at the left of the window that holds the panel buttons in the
/// "left_bar" mode of the floating layout, and the app-level buttons below them.
pub struct ActivityBar {
    left: Entity<PanelButtons>,
    right: Entity<PanelButtons>,
    bottom: Entity<PanelButtons>,
}

impl ActivityBar {
    pub fn new(
        _workspace: WeakEntity<Workspace>,
        left_dock: &Entity<Dock>,
        right_dock: &Entity<Dock>,
        bottom_dock: &Entity<Dock>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut buttons = |dock: &Entity<Dock>| {
            let dock = dock.clone();
            cx.new(|cx| PanelButtons::new(dock, PanelButtonsLocation::LeftBar, cx))
        };
        Self {
            left: buttons(left_dock),
            right: buttons(right_dock),
            bottom: buttons(bottom_dock),
        }
    }
}

/// A button of the bar: a muted (or coloured) icon that dispatches `action`.
fn bar_button(
    id: &'static str,
    icon: IconName,
    color: Color,
    label: &'static str,
    action: Box<dyn Action>,
    size: LeftBarSize,
) -> impl IntoElement {
    let tooltip_action = action.boxed_clone();
    div()
        .flex_none()
        .w(px(size.width))
        .h(px(size.row))
        .flex()
        .items_center()
        .justify_center()
        .child(
            IconButton::new(id, icon)
                .icon_size(IconSize::Custom(rems_from_px(size.icon)))
                .icon_color(color)
                .tab_index(0isize)
                .aria_label(label)
                .tooltip(move |_window, cx| Tooltip::for_action(label, &*tooltip_action, cx))
                .on_click(move |_, window, cx| {
                    window.dispatch_action(action.boxed_clone(), cx);
                }),
        )
}

/// The 18 px horizontal line that separates the groups of the bar.
fn bar_divider(size: LeftBarSize, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .my(px(2.))
        .ml(px((size.width - 18.) / 2.))
        .w(px(18.))
        .h(px(1.))
        .bg(ui::card_outline_color(cx))
}

impl Render for ActivityBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let idle = ui::idle_tool_color(cx);
        let size = LeftBarSize::get(cx);
        // Looked up by name: a failed lookup logs and draws no button.
        let debug = cx
            .build_action("debugger::Start", None)
            .log_err()
            .map(|action| {
                bar_button(
                    "start-debugger",
                    IconName::Debug,
                    idle,
                    "Debug",
                    action,
                    size,
                )
            });

        v_flex()
            .size_full()
            .gap(px(4.))
            .pb(px(6.))
            .child(
                // The top group gives way first when the window is short.
                v_flex()
                    .min_h_0()
                    // One pixel wider than the bar: the current button covers the card's border.
                    .w(px(size.width + 1.))
                    .overflow_hidden()
                    // The first button, with its curve, starts after the rounded corner of the card.
                    .pt(px(20.))
                    .pb(ui::CARD_FOOT)
                    .gap(px(4.))
                    .child(self.left.clone())
                    .child(self.right.clone()),
            )
            .child(div().flex_1())
            .child(
                // Repeats the last task, or opens the task list when nothing has run yet.
                div()
                    .relative()
                    .on_mouse_down(gpui::MouseButton::Right, |_, window, cx| {
                        window.dispatch_action(Box::new(zed_actions::Spawn::modal()), cx)
                    })
                    .child(bar_button(
                        "run-task",
                        IconName::PlayFilled,
                        Color::Success,
                        "Run Last Task",
                        Box::new(zed_actions::Rerun {
                            reevaluate_context: true,
                            ..Default::default()
                        }),
                        size,
                    ))
                    .child(
                        div().absolute().right(px(1.)).bottom(px(1.)).child(
                            IconButton::new("choose-task", IconName::ChevronDown)
                                .size(ButtonSize::None)
                                .icon_size(IconSize::Small)
                                .icon_color(idle)
                                .aria_label("Choose a Task")
                                .tooltip(|_window, cx| {
                                    Tooltip::for_action(
                                        "Choose a Task",
                                        &zed_actions::Spawn::modal(),
                                        cx,
                                    )
                                })
                                .on_click(|_, window, cx| {
                                    window
                                        .dispatch_action(Box::new(zed_actions::Spawn::modal()), cx);
                                }),
                        ),
                    ),
            )
            .children(debug)
            .child(bar_divider(size, cx))
            .child(self.bottom.clone())
            .child(bar_divider(size, cx))
            .child(bar_button(
                "project-search",
                IconName::MagnifyingGlass,
                idle,
                "Project Search",
                Box::new(crate::DeploySearch::default()),
                size,
            ))
            .child(bar_button(
                "extensions",
                IconName::Blocks,
                idle,
                "Extensions",
                Box::new(zed_actions::Extensions::default()),
                size,
            ))
            .child(bar_button(
                "settings",
                IconName::Settings,
                idle,
                "Settings",
                Box::new(zed_actions::OpenSettings),
                size,
            ))
    }
}
