use gpui::{AnyElement, App, Bounds, Role, canvas, fill, point, px, size};
use settings::{PanelButtonsLocation, Settings as _, SettingsContent, UiLayout};
use ui::prelude::*;
use util::ResultExt as _;
use workspace::{FloatingLayout, WorkspaceSettings};

use crate::{SettingsUiFile, update_settings_file};

/// The two layouts as cards with a small picture, and below them the places for the
/// panel buttons. The design is from Kuana (Berkay Akın, Apache-2.0 / MIT).
pub fn layout_cards(cx: &App) -> AnyElement {
    let floating = FloatingLayout::get(cx).is_some();
    let buttons = WorkspaceSettings::get_global(cx).panel_buttons;

    v_flex()
        .w_full()
        .gap_4()
        .child(
            h_flex()
                .w_full()
                .gap_3()
                .child(choice_card(
                    "Cards",
                    "Rounded areas with gaps.",
                    floating,
                    Some(UiLayout::Floating),
                    "ui_layout",
                    |content| content.workspace.ui_layout = Some(UiLayout::Floating),
                    cx,
                ))
                .child(choice_card(
                    "Classic",
                    "Square areas with lines.",
                    !floating,
                    Some(UiLayout::Classic),
                    "ui_layout",
                    |content| content.workspace.ui_layout = Some(UiLayout::Classic),
                    cx,
                )),
        )
        // The classic layout always has the panel buttons in the status bar.
        .when(floating, |this| {
            this.child(
                Label::new("Panel buttons")
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_3()
                    .child(choice_card(
                        "Left Bar",
                        "In a bar at the left. Tabs are in the title row.",
                        buttons == PanelButtonsLocation::LeftBar,
                        None,
                        "panel_buttons",
                        |content| {
                            content.workspace.panel_buttons = Some(PanelButtonsLocation::LeftBar)
                        },
                        cx,
                    ))
                    .child(choice_card(
                        "Title Bar",
                        "In the title row. The side panels are tabs.",
                        buttons == PanelButtonsLocation::TitleBar,
                        None,
                        "panel_buttons",
                        |content| {
                            content.workspace.panel_buttons = Some(PanelButtonsLocation::TitleBar)
                        },
                        cx,
                    )),
            )
        })
        .into_any_element()
}

fn choice_card(
    name: &'static str,
    description: &'static str,
    selected: bool,
    picture: Option<UiLayout>,
    json_path: &'static str,
    choose: fn(&mut SettingsContent),
    cx: &App,
) -> impl IntoElement + use<> {
    let colors = cx.theme().colors();
    let accent = colors.text_accent;
    let outline = ui::card_outline_color(cx);

    v_flex()
        .id(name)
        .role(Role::RadioButton)
        .aria_label(name)
        .aria_selected(selected)
        .tab_index(0_isize)
        .flex_1()
        .flex_basis(px(0.))
        .min_w_0()
        .rounded(px(10.))
        .overflow_hidden()
        .border_1()
        .border_color(if selected { accent } else { outline })
        .bg(colors.elevated_surface_background)
        .cursor_pointer()
        .hover(|style| style.border_color(accent.opacity(0.6)))
        .focus_visible(|style| style.border_color(accent))
        .children(picture.map(|layout| layout_picture(layout, cx)))
        .child(
            h_flex()
                .w_full()
                .p_3()
                .gap_3()
                .child(
                    v_flex().flex_1().min_w_0().child(Label::new(name)).child(
                        Label::new(description)
                            .size(LabelSize::Small)
                            .color(Color::Muted)
                            .truncate(),
                    ),
                )
                .child(h_flex().flex_none().size(px(16.)).justify_center().when(
                    selected,
                    |this| {
                        this.child(
                            Icon::new(IconName::Check)
                                .size(IconSize::Small)
                                .color(Color::Accent),
                        )
                    },
                )),
        )
        .on_click(move |_, window, cx| {
            update_settings_file(
                SettingsUiFile::User,
                Some(json_path),
                window,
                cx,
                move |content, _| choose(content),
            )
            .log_err();
        })
}

/// A side panel, an editor and a bottom panel, drawn as cards or edge to edge.
fn layout_picture(layout: UiLayout, cx: &App) -> impl IntoElement + use<> {
    let colors = cx.theme().colors();
    let area = colors.editor_background;
    let (canvas_color, gap, radius) = match layout {
        UiLayout::Floating => (colors.title_bar_background, px(5.), px(6.)),
        UiLayout::Classic => (colors.border, px(1.), px(0.)),
    };
    let edge = match layout {
        UiLayout::Floating => gap,
        UiLayout::Classic => px(0.),
    };

    div()
        .w_full()
        .h(px(132.))
        .p_3()
        .bg(colors.title_bar_background)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    window.paint_quad(fill(bounds, canvas_color));
                    let inner = bounds.inset(edge);
                    let side = inner.size.width * 0.22;
                    let bottom = inner.size.height * 0.26;
                    let right = inner.left() + side + gap;
                    let right_width = inner.size.width - side - gap;
                    let top_height = inner.size.height - bottom - gap;
                    for area_bounds in [
                        Bounds::new(inner.origin, size(side, inner.size.height)),
                        Bounds::new(point(right, inner.top()), size(right_width, top_height)),
                        Bounds::new(
                            point(right, inner.top() + top_height + gap),
                            size(right_width, bottom),
                        ),
                    ] {
                        window.paint_quad(fill(area_bounds, area).corner_radii(radius));
                    }
                },
            )
            .size_full(),
        )
}
