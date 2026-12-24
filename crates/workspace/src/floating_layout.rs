use gpui::{
    App, Bounds, DispatchPhase, Div, EntityId, Hsla, MouseMoveEvent, Pixels, Point, Window, canvas,
    div, fill, linear_color_stop, linear_gradient, point, px, size,
};
use settings::Settings as _;
use theme::ActiveTheme as _;
use ui::{ElevationIndex, prelude::*};

use crate::WorkspaceSettings;
use settings::PanelButtonsLocation;

/// The height of the title row in the floating layout.
pub const TITLE_ROW_HEIGHT: Pixels = px(37.);
/// The height of a row of tabs joined to the card below it.
pub const TAB_ROW_HEIGHT: Pixels = px(31.);

/// The sizes, in pixels, of the bar that holds the panel buttons in the left bar mode.
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct LeftBarSize {
    /// The width of the bar.
    pub width: f32,
    /// The height of a button's row.
    pub row: f32,
    /// The square behind a button that is hovered or selected.
    pub fill: f32,
    pub icon: f32,
}

impl LeftBarSize {
    pub fn get(cx: &App) -> Self {
        if WorkspaceSettings::get_global(cx).ui_compact_left_bar {
            Self {
                width: 40.,
                row: 32.,
                fill: 28.,
                icon: 16.,
            }
        } else {
            Self {
                width: 52.,
                row: 40.,
                fill: 34.,
                icon: 20.,
            }
        }
    }
}

/// The width of the editor in Zen mode, in buffer font sizes: about 100 characters and
/// the gutter.
pub const ZEN_WIDTH: f32 = 67.;

/// The part of the title row that is free for editor tabs in the left bar mode,
/// in window coordinates.
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct TitleRow {
    /// Right edge of the project and branch controls.
    pub left_end: Pixels,
    /// Left edge of the account and window controls.
    pub right_start: Pixels,
}

/// The geometry of the "floating" workspace layout, in which every dock and the
/// editor area is drawn as a rounded, elevated card, separated from its
/// neighbours by a gap of bare window background.
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct FloatingLayout {
    /// The space left between two neighbouring cards, and between a card and
    /// the edge of the window.
    pub gap: Pixels,
    /// The corner radius of every card.
    pub radius: Pixels,
}

impl FloatingLayout {
    /// The floating layout currently in effect, or `None` when the workspace is
    /// using the classic edge-to-edge layout.
    pub fn get(cx: &App) -> Option<Self> {
        let settings = WorkspaceSettings::get_global(cx);
        match settings.ui_layout {
            settings::UiLayout::Classic => None,
            settings::UiLayout::Floating => Some(Self {
                gap: px(settings.ui_card_gap.max(0.)),
                radius: px(settings.ui_card_radius.max(0.)),
            }),
        }
    }

    /// Where the panel buttons are shown. Always the status bar in the classic
    /// layout.
    pub fn panel_buttons(cx: &App) -> PanelButtonsLocation {
        if Self::get(cx).is_some() {
            WorkspaceSettings::get_global(cx).panel_buttons
        } else {
            PanelButtonsLocation::StatusBar
        }
    }

    /// The color of the surface the cards sit on, visible in the gaps between
    /// them. Themes that give the window and the panels the same background get
    /// a slightly darker one, so the cards stay distinguishable.
    pub fn canvas_background(&self, cx: &App) -> Hsla {
        let colors = cx.theme().colors();
        if colors.background == colors.panel_background {
            cx.theme().darken(colors.background, 0.04, 0.02)
        } else {
            colors.background
        }
    }

    /// The color of the hairline around a card and its joined tab.
    pub fn outline_color(&self, cx: &App) -> Hsla {
        ui::card_outline_color(cx)
    }

    /// Styles `card` as a floating card: rounded, elevated and drawn on top of
    /// the canvas. The caller is responsible for the card's own background, as
    /// docks and the editor area use different ones.
    pub fn style_card<E: Styled>(&self, card: E, cx: &App) -> E {
        card.rounded(self.radius)
            .shadow(ElevationIndex::ElevatedSurface.shadow(cx))
    }

    /// The overlay that gives a card its rounded corners, to be added as the
    /// last child of the card itself.
    ///
    /// GPUI masks content to rectangular bounds only, so a card's rounded
    /// corners are painted over by any descendant that fills its own background
    /// — which most panels do. This is a ring in the canvas color whose inner
    /// edge is a rounded rectangle of exactly [`Self::radius`]: a quad with
    /// corner radius `2 * radius` and a border `radius` wide has an inner edge
    /// of radius `radius`, so placing it inset by `-radius` leaves the corners
    /// covered and the rest of the card untouched. The card clips the ring's
    /// outer half away, so it never bleeds into the gap.
    pub fn corner_mask(&self, cx: &App) -> Div {
        let inset = -self.radius;
        div()
            .absolute()
            .top(inset)
            .left(inset)
            .right(inset)
            .bottom(inset)
            .rounded(self.radius * 2.)
            .border(self.radius)
            .border_color(self.canvas_background(cx))
    }

    /// The hairline outline drawn along a card's rounded edge, to be added after
    /// [`Self::corner_mask`] so it is not covered by it.
    pub fn outline(&self, cx: &App) -> Div {
        div()
            .absolute()
            .inset_0()
            .rounded(self.radius)
            .border_1()
            .border_color(self.outline_color(cx))
            .child(edge_sheen(self.radius, cx))
    }
}

/// Sides shorter than this get no sheen: there it looks like a smudge.
const SHEEN_MIN_EDGE: Pixels = px(160.);

/// Light on the edges of a card: a line over the outline that brightens and fades at
/// its left, right and bottom, and a spot that follows the pointer when it is near an
/// edge. Kuana's effect (Berkay Akın, Apache-2.0 / MIT).
fn edge_sheen(radius: Pixels, cx: &App) -> impl IntoElement + use<> {
    let strength = if cx.theme().appearance().is_light() {
        0.3
    } else {
        0.45
    };
    let light = cx.theme().colors().text;
    let follows_pointer = WorkspaceSettings::get_global(cx).ui_edge_light;
    canvas(
        |_, window, _| window.current_view(),
        move |bounds, view, window, _| {
            let line = px(1.);
            // Paints one half of a sheen, clear at one end and lit at the other.
            let mut half = |bounds: Bounds<Pixels>, angle: f32, from: f32, to: f32| {
                window.paint_quad(fill(
                    bounds,
                    linear_gradient(
                        angle,
                        linear_color_stop(light.opacity(from), 0.),
                        linear_color_stop(light.opacity(to), 1.),
                    ),
                ));
            };
            let height = bounds.size.height - radius * 2.;
            if height >= SHEEN_MIN_EDGE {
                // The light comes from the upper left: the left edge shines more.
                for (x, start, alpha) in [
                    (bounds.left(), 0.3, strength),
                    (bounds.right() - line, 0.05, strength * 0.5),
                ] {
                    let part = size(line, height * 0.28);
                    let top = bounds.top() + radius + height * start;
                    half(Bounds::new(point(x, top), part), 180., 0., alpha);
                    half(
                        Bounds::new(point(x, top + part.height), part),
                        180.,
                        alpha,
                        0.,
                    );
                }
            }
            let width = bounds.size.width - radius * 2.;
            if width >= SHEEN_MIN_EDGE {
                let part = size(width * 0.25, line);
                let left = bounds.left() + radius + width * 0.1;
                let y = bounds.bottom() - line;
                let alpha = strength * 0.6;
                half(Bounds::new(point(left, y), part), 90., 0., alpha);
                half(
                    Bounds::new(point(left + part.width, y), part),
                    90.,
                    alpha,
                    0.,
                );
            }
            if follows_pointer {
                pointer_light(bounds, radius, light, strength, view, window);
            }
        },
    )
    .absolute()
    // The insets count from inside the border: this covers it.
    .top(px(-1.))
    .bottom(px(-1.))
    .left(px(-1.))
    .right(px(-1.))
}

/// How near to an edge the pointer must be to light it.
const LIGHT_REACH: Pixels = px(70.);
/// The distance from the brightest point of the light to its end, along the edge.
const LIGHT_LENGTH: Pixels = px(150.);
/// The light moves in steps of this size, to draw less often.
const LIGHT_STEP: f32 = 6.;

/// Where the pointer lights a card: its position in steps, or `None` when it is too far
/// from every lit edge.
fn light_step(bounds: Bounds<Pixels>, pointer: Point<Pixels>) -> Option<(i32, i32)> {
    let near = |distance: Pixels| distance.abs() < LIGHT_REACH;
    let beside =
        pointer.y > bounds.top() - LIGHT_REACH && pointer.y < bounds.bottom() + LIGHT_REACH;
    let below = pointer.x > bounds.left() - LIGHT_REACH && pointer.x < bounds.right() + LIGHT_REACH;
    let lit = beside && (near(pointer.x - bounds.left()) || near(pointer.x - bounds.right()))
        || below && near(pointer.y - bounds.bottom());
    let step = |value: Pixels| (f32::from(value) / LIGHT_STEP).round() as i32;
    lit.then(|| (step(pointer.x), step(pointer.y)))
}

/// Paints the light at the pointer and draws `view`, the owner of the card, again when
/// the pointer has moved it.
fn pointer_light(
    bounds: Bounds<Pixels>,
    radius: Pixels,
    light: Hsla,
    strength: f32,
    view: EntityId,
    window: &mut Window,
) {
    let pointer = window.mouse_position();
    let painted = window
        .is_window_hovered()
        .then(|| light_step(bounds, pointer))
        .flatten();
    if painted.is_some() {
        let line = px(1.);
        let peak = |distance: Pixels| {
            let near = (1. - distance.abs() / LIGHT_REACH).max(0.);
            (strength * 1.6 * near * near).min(1.)
        };
        // The straight part of an edge from `start` to `end`, lit around `center`.
        let mut paint =
            |vertical: bool, at: Pixels, start: Pixels, end: Pixels, center: Pixels, peak: f32| {
                let alpha_at = |position: Pixels| {
                    peak * (1. - (position - center).abs() / LIGHT_LENGTH).clamp(0., 1.)
                };
                for (from, to) in [
                    (center - LIGHT_LENGTH, center),
                    (center, center + LIGHT_LENGTH),
                ] {
                    let (from, to) = (from.max(start), to.min(end));
                    if peak <= 0.01 || to <= from {
                        continue;
                    }
                    let (origin, size, angle) = if vertical {
                        (point(at, from), size(line, to - from), 180.)
                    } else {
                        (point(from, at), size(to - from, line), 90.)
                    };
                    window.paint_quad(fill(
                        Bounds::new(origin, size),
                        linear_gradient(
                            angle,
                            linear_color_stop(light.opacity(alpha_at(from)), 0.),
                            linear_color_stop(light.opacity(alpha_at(to)), 1.),
                        ),
                    ));
                }
            };
        let (top, bottom) = (bounds.top() + radius, bounds.bottom() - radius);
        let (left, right) = (bounds.left() + radius, bounds.right() - radius);
        paint(
            true,
            bounds.left(),
            top,
            bottom,
            pointer.y,
            peak(pointer.x - bounds.left()),
        );
        paint(
            true,
            bounds.right() - line,
            top,
            bottom,
            pointer.y,
            peak(pointer.x - bounds.right()),
        );
        paint(
            false,
            bounds.bottom() - line,
            left,
            right,
            pointer.x,
            peak(pointer.y - bounds.bottom()),
        );
    }

    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase == DispatchPhase::Capture && light_step(bounds, event.position) != painted {
            cx.notify(view);
        }
    });
}
