use gpui::{Context, Entity, IntoElement, Render, WeakEntity, Window};
use settings::PanelButtonsLocation;
use ui::prelude::*;

use crate::{Workspace, dock::{Dock, PanelButtons}};

/// The bar at the left of the window that holds the panel buttons in the
/// "left_bar" mode of the floating layout.
pub struct ActivityBar {
    workspace: WeakEntity<Workspace>,
    left: Entity<PanelButtons>,
    right: Entity<PanelButtons>,
    bottom: Entity<PanelButtons>,
}

impl ActivityBar {
    pub fn new(
        workspace: WeakEntity<Workspace>,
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
            workspace,
            left: buttons(left_dock),
            right: buttons(right_dock),
            bottom: buttons(bottom_dock),
        }
    }
}

impl Render for ActivityBar {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .child(self.left.clone())
            .child(self.right.clone())
            .child(self.bottom.clone())
    }
}
