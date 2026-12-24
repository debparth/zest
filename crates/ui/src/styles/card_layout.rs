use gpui::{App, Div, Global, Hsla, Pixels, Styled as _, div, prelude::*, px};
use theme::ActiveTheme as _;

use crate::Color;
use crate::traits::styled_ext::StyledExt;

/// The corner radius of the workspace cards while the "floating" UI layout is
/// active. The `ui` crate cannot read the workspace settings, so the workspace
/// keeps this up to date.
#[derive(Default)]
pub struct CardRadius(pub Option<Pixels>);

impl Global for CardRadius {}

/// The card radius of the "floating" UI layout, or `None` in the classic layout.
/// Components use it to choose their rounded variant.
pub fn card_radius(cx: &App) -> Option<Pixels> {
    cx.try_global::<CardRadius>().and_then(|radius| radius.0)
}

/// The size of the curved foot that joins a tab to its card.
pub const CARD_FOOT: Pixels = px(8.);

/// The colour of the hairlines of the "floating" layout.
pub fn card_outline_color(cx: &App) -> Hsla {
    cx.theme().colors().text.opacity(theme::HAIRLINE_OPACITY)
}

/// The corner of a foot around which its curve is drawn: the one away from both the
/// tab and the card.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FootCenter {
    TopLeft,
    TopRight,
    BottomLeft,
}

/// The curved foot between a tab and the card it joins: a square filled with the
/// card's colour, except for a quarter circle around `center`, with the hairline along
/// the curve. The caller places it; it must overlap the hairlines of the tab and card.
///
/// GPUI cannot clip to curves, so it is a thick ring clipped to the square. The
/// technique is from Kuana (Berkay Akın, Apache-2.0 / MIT).
pub fn card_foot(center: FootCenter, fill: Hsla, edge: Hsla) -> Div {
    let hole = CARD_FOOT - px(1.);
    let ring = |width: Pixels, color: Hsla| {
        let outer = hole + width;
        let near = -outer;
        let far = CARD_FOOT - outer;
        let (left, top) = match center {
            FootCenter::TopLeft => (near, near),
            FootCenter::TopRight => (far, near),
            FootCenter::BottomLeft => (near, far),
        };
        div()
            .absolute()
            .left(left)
            .top(top)
            .size(outer * 2.)
            .rounded(outer)
            .border(width)
            .border_color(color)
            // Its own colour, clear: transparent black would darken the inner edge.
            .bg(color.alpha(0.))
    };
    div()
        .absolute()
        .size(CARD_FOOT)
        .overflow_hidden()
        .child(ring(CARD_FOOT, fill))
        .child(ring(px(1.), edge))
}

/// The outline of a tab that stands on its card, with the two feet that join them. The
/// tab must be `relative` and have no border: GPUI paints a border over the children, so
/// a straight line would show past the curve of a foot.
pub fn tab_joint(radius: Pixels, fill: Hsla, edge: Hsla) -> [Div; 3] {
    [
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom(CARD_FOOT)
            .rounded_t(radius)
            .border_t_1()
            .border_l_1()
            .border_r_1()
            .border_color(edge),
        card_foot(FootCenter::TopLeft, fill, edge)
            .left(px(1.) - CARD_FOOT)
            .bottom_0(),
        card_foot(FootCenter::TopRight, fill, edge)
            .right(px(1.) - CARD_FOOT)
            .bottom_0(),
    ]
}

/// The same as [`tab_joint`] for a button at the left of its card. The button must end
/// on the card's hairline.
pub fn side_joint(radius: Pixels, fill: Hsla, edge: Hsla) -> [Div; 3] {
    [
        div()
            .absolute()
            .top_0()
            .left_0()
            .bottom_0()
            .right(CARD_FOOT)
            .rounded_l(radius)
            .border_t_1()
            .border_l_1()
            .border_b_1()
            .border_color(edge),
        card_foot(FootCenter::TopLeft, fill, edge)
            .right_0()
            .top(px(1.) - CARD_FOOT),
        card_foot(FootCenter::BottomLeft, fill, edge)
            .right_0()
            .bottom(px(1.) - CARD_FOOT),
    ]
}

/// The colour of an idle tool icon on the window canvas of the "floating"
/// layout: muted text with a small part of the accent, dimmed.
pub fn idle_tool_color(cx: &App) -> Color {
    let colors = cx.theme().colors();
    Color::Custom(
        colors
            .text_muted
            .blend(colors.text_accent.opacity(0.2))
            .opacity(0.62),
    )
}

/// The colour of a line across a panel: the light hairline on a card, since the
/// border colour of a theme can be that of the canvas and would cut the card.
pub fn panel_rule_color(cx: &App) -> Hsla {
    if card_radius(cx).is_some() {
        card_outline_color(cx)
    } else {
        cx.theme().colors().border
    }
}

/// The frame that every text field shares in the "floating" layout: 32 px high, rounded,
/// with an accent border while it has the focus. Does nothing in the classic layout.
pub fn card_field<E: Styled>(field: E, focused: bool, has_error: bool, cx: &App) -> E {
    if card_radius(cx).is_none() {
        return field;
    }
    let colors = cx.theme().colors();
    let border = if has_error {
        Color::Error.color(cx)
    } else if focused {
        colors.text_accent
    } else {
        card_outline_color(cx)
    };
    field
        .min_h(px(32.))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .bg(colors.editor_background)
}

/// The background of a header row at the top of a panel: none of its own on a card.
pub fn panel_header_background(cx: &App) -> Hsla {
    let colors = cx.theme().colors();
    if card_radius(cx).is_some() {
        colors.panel_background
    } else {
        colors.tab_bar_background
    }
}

/// The surface of a small dialog: in the "floating" layout the same as that of the large ones.
pub fn small_dialog<E: StyledExt>(dialog: E, cx: &App) -> E {
    if card_radius(cx).is_some() {
        dialog.elevation_3(cx)
    } else {
        dialog.elevation_2(cx)
    }
}

/// The background of a strip at the top or bottom edge of a dialog. GPUI clips children to
/// rectangles, so in the "floating" layout it would fill the round corners of the dialog:
/// there the strip has no background of its own.
pub fn dialog_strip<E: Styled>(strip: E, background: Hsla, cx: &App) -> E {
    if card_radius(cx).is_some() {
        strip
    } else {
        strip.bg(background)
    }
}
