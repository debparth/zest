use gpui::{
    App, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, Subscription,
    WeakEntity, WindowHandle,
};
use ui::{ElevationIndex, Tooltip, prelude::*};
use util::ResultExt as _;
use workspace::{FloatingLayout, ModalView, MultiWorkspace};

use crate::SettingsWindow;

const WIDTH: Pixels = px(920.);
const MAX_HEIGHT: Pixels = px(900.);
/// The space kept free between the dialog and the edges of the window.
const MARGIN: Pixels = px(44.);

/// The settings as a dialog over the editor: how the floating layout shows them.
pub(crate) struct SettingsDialog {
    view: Entity<SettingsWindow>,
    _dismiss: Subscription,
}

/// Opens the dialog in `workspace_window`, or uses the one that is open there already,
/// then runs `callback` on it.
pub(crate) fn open(
    workspace_window: WindowHandle<MultiWorkspace>,
    cx: &mut App,
    callback: impl FnOnce(&mut SettingsWindow, &mut Window, &mut Context<SettingsWindow>) + 'static,
) {
    // The settings read every workspace, so none may be in the middle of an update.
    cx.defer(move |cx| {
        workspace_window
            .update(cx, |multi_workspace, window, cx| {
                window.activate_window();
                let workspace = multi_workspace.workspace().clone();
                let dialog = workspace.read(cx).active_modal::<SettingsDialog>(cx);
                let view = if let Some(dialog) = dialog {
                    dialog.read(cx).view.clone()
                } else {
                    let previous_focus = window.focused(cx);
                    let view = cx.new(|cx| {
                        SettingsWindow::build(
                            Some(workspace_window),
                            Some(workspace.downgrade()),
                            window,
                            cx,
                        )
                    });
                    // The view took the focus. The dialog layer remembers what has it now,
                    // to give it back when the dialog closes.
                    if let Some(previous_focus) = previous_focus {
                        previous_focus.focus(window, cx);
                    }
                    workspace.update(cx, |workspace, cx| {
                        workspace.toggle_modal(window, cx, |_, cx| SettingsDialog {
                            _dismiss: cx.subscribe(&view, |_, _, _: &DismissEvent, cx| {
                                cx.emit(DismissEvent)
                            }),
                            view: view.clone(),
                        });
                    });
                    view
                };
                // After the dialog layer has moved the focus, so that `callback` can too.
                window.defer(cx, move |window, cx| {
                    view.update(cx, |view, cx| callback(view, window, cx));
                });
            })
            .log_err();
    });
}

/// The settings shown in `window`, as its content or as a dialog.
pub(crate) fn settings_view(window: &Window, cx: &App) -> Option<Entity<SettingsWindow>> {
    if let Some(view) = window.root::<SettingsWindow>().flatten() {
        return Some(view);
    }
    let multi_workspace = window.root::<MultiWorkspace>().flatten()?;
    let workspace = multi_workspace.read(cx).workspace().read(cx);
    let dialog = workspace.active_modal::<SettingsDialog>(cx)?;
    Some(dialog.read(cx).view.clone())
}

/// Closes a dialog that would cover what the workspace shows next. A settings window of
/// its own stays open.
pub(crate) fn close_before(
    settings: &WeakEntity<SettingsWindow>,
    window: &mut Window,
    cx: &mut App,
) {
    settings
        .update(cx, |settings, cx| {
            if settings.dialog_of.is_some() {
                settings.close(window, cx);
            }
        })
        .log_err();
}

impl EventEmitter<DismissEvent> for SettingsDialog {}

impl ModalView for SettingsDialog {}

impl Focusable for SettingsDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.view.read(cx).search_bar.focus_handle(cx)
    }
}

impl Render for SettingsDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        // The dialog layer places its content 5 rems below the top of the window.
        let layer_top = window.rem_size() * 5.;
        let background = FloatingLayout::get(cx).map_or(cx.theme().colors().background, |layout| {
            layout.canvas_background(cx)
        });

        v_flex()
            .id("settings-dialog")
            .role(gpui::Role::Dialog)
            .aria_label("Settings")
            .mt(MARGIN - layer_top)
            .w(WIDTH.min(viewport.width - MARGIN * 2.))
            .h(MAX_HEIGHT.min(viewport.height - MARGIN * 2.))
            .rounded(px(14.))
            .bg(background)
            .border_1()
            .border_color(ui::card_outline_color(cx))
            .shadow(ElevationIndex::ModalSurface.shadow(cx))
            .child(
                h_flex()
                    .relative()
                    .flex_none()
                    .h(px(36.))
                    .justify_center()
                    .child(Label::new("Settings").weight(FontWeight::MEDIUM))
                    .child(
                        h_flex().absolute().right_2().top_0().h_full().child(
                            IconButton::new("close-settings", IconName::Close)
                                .icon_size(IconSize::Small)
                                .icon_color(Color::Muted)
                                .tooltip(Tooltip::text("Close Settings"))
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                        ),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.view.clone()))
    }
}
