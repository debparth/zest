use std::time::Duration;

use gpui::{
    Action, AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    Pixels, Render, SharedString, Subscription, Task, WeakEntity, Window, px,
};
use project::Project;
use ui::{Tooltip, prelude::*};

use crate::{
    FloatingLayout, HideStatusItem, Workspace,
    dock::{DockPosition, Panel, PanelBadge, PanelEvent},
    item::Item,
};

/// How long, and how often, a restored panel waits for what its view needs, such as
/// the repository of a project that is still being scanned.
const RESTORE_ATTEMPTS: usize = 40;
const RESTORE_INTERVAL: Duration = Duration::from_millis(500);

/// Project events come in groups, so the badge waits for the end of a group.
const BADGE_DELAY: Duration = Duration::from_millis(30);

/// An item that the floating layout shows in a panel of the bottom dock. In the classic
/// layout it is always a tab.
pub trait DockedItem: Item {
    const PANEL_NAME: &'static str;
    const PANEL_TITLE: &'static str;
    const PANEL_ICON: IconName;
    const PANEL_PRIORITY: u32;

    /// The action that shows the item, which is also that of the panel's button.
    fn open_action() -> Box<dyn Action>;

    /// Makes the view, or returns `None` when the project has nothing for it yet.
    fn create(
        workspace: &mut Workspace,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<Entity<Self>>;

    /// Tells the item whether it is in the panel (`true`) or in a tab.
    fn set_docked(&mut self, docked: bool, window: &mut Window, cx: &mut Context<Self>);

    /// The title row above the item, or `None` when the item draws it itself with
    /// `item_panel_title` and `item_panel_buttons`.
    fn render_panel_header(
        view: &Entity<Self>,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement>;

    /// The count on the panel's button.
    fn badge(_: &Project, _: &App) -> Option<PanelBadge> {
        None
    }

    /// Whether `event` can change the result of `badge`.
    fn changes_badge(_: &project::Event) -> bool {
        false
    }

    /// Whether the user's settings show the panel's button.
    fn shows_button(_: &App) -> bool {
        true
    }

    /// How to hide the panel's button in the user's settings.
    fn hide_button_setting() -> Option<HideStatusItem> {
        None
    }
}

/// A panel of the bottom dock that shows one `DockedItem`.
pub struct ItemPanel<T: DockedItem> {
    workspace: WeakEntity<Workspace>,
    focus_handle: FocusHandle,
    view: Option<(Entity<T>, Subscription)>,
    active: bool,
    restore_task: Option<Task<()>>,
    badge: Option<PanelBadge>,
    badge_task: Option<Task<()>>,
    _project_subscription: Subscription,
}

impl<T: DockedItem> ItemPanel<T> {
    pub fn add_to(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
        let handle = workspace.weak_handle();
        let project = workspace.project().clone();
        let panel = cx.new(|cx| Self {
            workspace: handle,
            focus_handle: cx.focus_handle(),
            view: None,
            active: false,
            restore_task: None,
            badge: T::badge(project.read(cx), cx),
            badge_task: None,
            _project_subscription: cx.subscribe(&project, |this: &mut Self, project, event, cx| {
                if T::changes_badge(event) {
                    this.update_badge(project, cx);
                }
            }),
        });
        workspace.add_panel(panel, window, cx);
    }

    fn update_badge(&mut self, project: Entity<Project>, cx: &mut Context<Self>) {
        self.badge_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(BADGE_DELAY).await;
            this.update(cx, |this, cx| {
                let badge = T::badge(project.read(cx), cx);
                if this.badge != badge {
                    this.badge = badge;
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /// Shows and focuses the panel, with `replacement` as its view when there is one.
    /// Returns `None` in the classic layout and when there is nothing to show.
    pub fn open(
        workspace: &mut Workspace,
        replacement: Option<Entity<T>>,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<Entity<T>> {
        FloatingLayout::get(cx)?;
        let panel = workspace.panel::<Self>(cx)?;
        let current = panel.read(cx).view().cloned();
        let view = match (replacement, current) {
            (None, Some(current)) => current,
            (replacement, _) => {
                let view = match replacement {
                    Some(view) => view,
                    None => T::create(workspace, window, cx)?,
                };
                Self::attach(&panel, &view, workspace, window, cx);
                view
            }
        };
        workspace.reveal_panel::<Self>(window, cx);
        workspace.focus_panel::<Self>(window, cx);
        Some(view)
    }

    pub fn view(&self) -> Option<&Entity<T>> {
        self.view.as_ref().map(|(view, _)| view)
    }

    fn attach(
        panel: &Entity<Self>,
        view: &Entity<T>,
        workspace: &mut Workspace,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        view.update(cx, |view, cx| {
            view.set_docked(true, window, cx);
            view.added_to_workspace(workspace, window, cx);
        });
        panel.update(cx, |panel, cx| {
            let subscription = cx.observe(view, |_, _, cx| cx.notify());
            panel.view = Some((view.clone(), subscription));
            cx.notify();
        });
    }

    /// Makes the view of a panel that the dock opened without `open`.
    fn restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.restore_task = Some(cx.spawn_in(window, async move |this, cx| {
            for _ in 0..RESTORE_ATTEMPTS {
                let workspace = this.read_with(cx, |this, _| {
                    (this.active && this.view.is_none())
                        .then(|| this.workspace.upgrade())
                        .flatten()
                });
                let (Ok(Some(workspace)), Some(panel)) = (workspace, this.upgrade()) else {
                    return;
                };
                let restored = workspace.update_in(cx, |workspace, window, cx| {
                    match T::create(workspace, window, cx) {
                        Some(view) => {
                            Self::attach(&panel, &view, workspace, window, cx);
                            true
                        }
                        None => false,
                    }
                });
                if !matches!(restored, Ok(false)) {
                    return;
                }
                drop(panel);
                cx.background_executor().timer(RESTORE_INTERVAL).await;
            }
        }));
    }

    pub fn move_to_tab(
        workspace: &mut Workspace,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let Some(panel) = workspace.panel::<Self>(cx) else {
            return;
        };
        let Some((view, _)) = panel.update(cx, |panel, cx| {
            cx.notify();
            panel.view.take()
        }) else {
            return;
        };
        workspace.close_panel::<Self>(window, cx);
        view.update(cx, |view, cx| view.set_docked(false, window, cx));
        workspace.add_item_to_active_pane(Box::new(view), None, true, window, cx);
    }
}

/// The name at the start of the title row, with a muted `detail` such as a count.
pub fn item_panel_title<T: DockedItem>(detail: Option<SharedString>) -> impl IntoElement {
    h_flex()
        .flex_none()
        .gap_1p5()
        .child(
            Icon::new(T::PANEL_ICON)
                .size(IconSize::Small)
                .color(Color::Accent),
        )
        .child(Label::new(T::PANEL_TITLE).size(LabelSize::Small))
        .children(detail.map(|detail| {
            Label::new(detail)
                .size(LabelSize::Small)
                .color(Color::Muted)
        }))
}

/// The buttons at the end of the title row: move the item to a tab, and close the panel.
pub fn item_panel_buttons<T: DockedItem>(workspace: WeakEntity<Workspace>) -> impl IntoElement {
    let for_tab = workspace.clone();
    h_flex()
        .flex_none()
        .gap_1()
        .child(
            IconButton::new("item-panel-open-tab", IconName::ArrowUpRight)
                .icon_size(IconSize::Small)
                .icon_color(Color::Muted)
                .aria_label("Open as Tab")
                .tooltip(Tooltip::text("Open as Tab"))
                .on_click(move |_, window, cx| {
                    for_tab
                        .update(cx, |workspace, cx| {
                            ItemPanel::<T>::move_to_tab(workspace, window, cx)
                        })
                        .ok();
                }),
        )
        .child(
            IconButton::new("item-panel-close", IconName::Close)
                .icon_size(IconSize::Small)
                .icon_color(Color::Muted)
                .aria_label("Close Panel")
                .tooltip(Tooltip::text("Close Panel"))
                .on_click(move |_, window, cx| {
                    workspace
                        .update(cx, |workspace, cx| {
                            workspace.close_panel::<ItemPanel<T>>(window, cx)
                        })
                        .ok();
                }),
        )
}

impl<T: DockedItem> EventEmitter<PanelEvent> for ItemPanel<T> {}

impl<T: DockedItem> Focusable for ItemPanel<T> {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl<T: DockedItem> Render for ItemPanel<T> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.view().cloned();
        let header = view
            .as_ref()
            .and_then(|view| T::render_panel_header(view, self.workspace.clone(), window, cx));
        v_flex()
            .key_context(T::PANEL_NAME)
            .track_focus(&self.focus_handle)
            .size_full()
            .children(header)
            .map(|this| match view {
                Some(view) => this.child(div().flex_1().min_h_0().w_full().child(view)),
                None => this.items_center().justify_center().child(
                    Label::new(format!("{} has nothing to show yet", T::PANEL_TITLE))
                        .color(Color::Muted),
                ),
            })
    }
}

impl<T: DockedItem> Panel for ItemPanel<T> {
    fn persistent_name() -> &'static str {
        T::PANEL_NAME
    }

    fn panel_key() -> &'static str {
        T::PANEL_NAME
    }

    fn activation_focus_handle(&self, cx: &App) -> FocusHandle {
        match self.view() {
            Some(view) => view.focus_handle(cx),
            None => self.focus_handle.clone(),
        }
    }

    fn position(&self, _: &Window, _: &App) -> DockPosition {
        DockPosition::Bottom
    }

    fn position_is_valid(&self, position: DockPosition) -> bool {
        position == DockPosition::Bottom
    }

    fn set_position(&mut self, _: DockPosition, _: &mut Window, _: &mut Context<Self>) {}

    fn default_size(&self, _: &Window, _: &App) -> Pixels {
        px(320.)
    }

    fn icon(&self, _: &Window, cx: &App) -> Option<IconName> {
        (FloatingLayout::get(cx).is_some() && T::shows_button(cx)).then_some(T::PANEL_ICON)
    }

    fn icon_tooltip(&self, _: &Window, _: &App) -> Option<&'static str> {
        Some(T::PANEL_TITLE)
    }

    fn icon_badge(&self, _: &App) -> Option<PanelBadge> {
        self.badge.clone()
    }

    fn hide_button_setting(&self, _: &App) -> Option<HideStatusItem> {
        T::hide_button_setting()
    }

    fn toggle_action(&self) -> Box<dyn Action> {
        T::open_action()
    }

    fn enabled(&self, cx: &App) -> bool {
        FloatingLayout::get(cx).is_some()
    }

    fn set_active(&mut self, active: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.active = active;
        if active && self.view.is_none() {
            self.restore(window, cx);
        }
    }

    fn activation_priority(&self) -> u32 {
        T::PANEL_PRIORITY
    }
}
