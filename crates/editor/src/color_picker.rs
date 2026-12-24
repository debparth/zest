//! The popup that changes a colour in the text. It opens with a click on the colour square
//! that a language server puts before the colour, or with an action at the cursor.

use std::{cell::Cell, fmt::Write as _, ops::Range, rc::Rc};

use gpui::{
    Background, Bounds, ColorSpace, Context, DismissEvent, Entity, EventEmitter, FocusHandle,
    Focusable, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    Rgba, Subscription, WeakEntity, Window, black, canvas, checkerboard, hsla, linear_color_stop,
    linear_gradient, relative, white,
};
use multi_buffer::Anchor;
use text::TransactionId;
use ui::prelude::*;

use crate::{
    Editor, EditorEvent,
    actions::{Cancel, Newline, OpenColorPicker},
};

const FIELD_HEIGHT: Pixels = px(124.);
const BAR_HEIGHT: Pixels = px(12.);
const THUMB_SIZE: Pixels = px(14.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColorFormat {
    Hex,
    Rgb,
    Hsl,
}

/// How a colour is written, so that a changed colour keeps the form of the old one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ColorStyle {
    format: ColorFormat,
    uppercase: bool,
    /// The opacity is always written, also when it is 100%.
    alpha: bool,
    /// `rgb(1 2 3 / 50%)` in place of `rgba(1, 2, 3, 0.5)`.
    spaces: bool,
}

impl ColorStyle {
    fn new(format: ColorFormat) -> Self {
        Self {
            format,
            uppercase: false,
            alpha: false,
            spaces: false,
        }
    }

    fn write(&self, color: Rgba) -> String {
        let alpha = (color.a * 100.).round() / 100.;
        let show_alpha = self.alpha || alpha < 1.;
        let byte = |channel: f32| (channel.clamp(0., 1.) * 255.).round() as u8;
        let [r, g, b] = [color.r, color.g, color.b].map(byte);
        let (name, channels) = match self.format {
            ColorFormat::Hex => {
                let mut text = format!("#{r:02x}{g:02x}{b:02x}");
                if self.alpha || byte(color.a) < 255 {
                    write!(text, "{:02x}", byte(color.a)).ok();
                }
                return if self.uppercase {
                    text.to_uppercase()
                } else {
                    text
                };
            }
            ColorFormat::Rgb => ("rgb", [r.to_string(), g.to_string(), b.to_string()]),
            ColorFormat::Hsl => {
                let (hue, saturation, lightness) = rgb_to_hsl(color);
                (
                    "hsl",
                    [
                        short_number(hue * 360. % 360., 1),
                        format!("{}%", short_number(saturation * 100., 1)),
                        format!("{}%", short_number(lightness * 100., 1)),
                    ],
                )
            }
        };
        let alpha = short_number(alpha, 2);
        match (self.spaces, show_alpha) {
            (true, true) => format!("{name}({} / {alpha})", channels.join(" ")),
            (true, false) => format!("{name}({})", channels.join(" ")),
            (false, true) => format!("{name}a({}, {alpha})", channels.join(", ")),
            (false, false) => format!("{name}({})", channels.join(", ")),
        }
    }
}

/// The number with at most `digits` decimals and no zeros at the end.
fn short_number(value: f32, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Reads a colour that the picker can replace. `known` is the colour that the language
/// server gave for this text: it is used for the forms that are not calculated here, such as
/// `oklch(…)` and names. Returns `None` for a text that is not a colour value, such as a
/// Tailwind class or a number.
fn read_color(text: &str, known: Option<Rgba>, names: bool) -> Option<(Rgba, ColorStyle)> {
    let text = text.trim();
    if let Some(digits) = text.strip_prefix('#') {
        return read_hex(digits);
    }
    if let Some((name, arguments)) = text.strip_suffix(')').and_then(|text| text.split_once('(')) {
        let name = name.to_ascii_lowercase();
        let format = match name.as_str() {
            "rgb" | "rgba" => ColorFormat::Rgb,
            "hsl" | "hsla" => ColorFormat::Hsl,
            "hwb" | "lab" | "lch" | "oklab" | "oklch" | "color" => {
                return Some((known?, ColorStyle::new(ColorFormat::Hex)));
            }
            _ => return None,
        };
        let spaces = !arguments.contains(',');
        return match read_channels(arguments, format) {
            Some((color, alpha)) => Some((
                color,
                ColorStyle {
                    alpha,
                    spaces,
                    ..ColorStyle::new(format)
                },
            )),
            // For example `rgb(var(--red) 0 0)`: a new value would lose the variable.
            None => None,
        };
    }
    let is_name = names && !text.is_empty() && text.chars().all(|c| c.is_ascii_alphabetic());
    is_name
        .then_some(known)
        .flatten()
        .map(|color| (color, ColorStyle::new(ColorFormat::Hex)))
}

fn read_hex(digits: &str) -> Option<(Rgba, ColorStyle)> {
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let long = match digits.len() {
        3 | 4 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 | 8 => digits.to_string(),
        _ => return None,
    };
    let channel = |index: usize| {
        let byte = u8::from_str_radix(long.get(index * 2..index * 2 + 2)?, 16).ok()?;
        Some(byte as f32 / 255.)
    };
    Some((
        Rgba {
            r: channel(0)?,
            g: channel(1)?,
            b: channel(2)?,
            a: channel(3).unwrap_or(1.),
        },
        ColorStyle {
            uppercase: digits.bytes().any(|byte| byte.is_ascii_uppercase()),
            alpha: long.len() == 8,
            ..ColorStyle::new(ColorFormat::Hex)
        },
    ))
}

/// The colour between the brackets of `rgb(…)` or `hsl(…)`, and whether it has an opacity.
fn read_channels(arguments: &str, format: ColorFormat) -> Option<(Rgba, bool)> {
    let (channels, alpha) = if arguments.contains(',') {
        let mut parts = arguments.split(',').map(str::trim).collect::<Vec<_>>();
        let alpha = (parts.len() == 4).then(|| parts.pop()).flatten();
        (parts, alpha)
    } else {
        let (channels, alpha) = match arguments.split_once('/') {
            Some((channels, alpha)) => (channels, Some(alpha.trim())),
            None => (arguments, None),
        };
        (channels.split_whitespace().collect(), alpha)
    };
    let [first, second, third] = channels.as_slice() else {
        return None;
    };
    let a = alpha.map_or(Some(1.), |alpha| number(alpha, 1.))?;
    let color = match format {
        ColorFormat::Hsl => {
            let percent = |text: &str| number(text.trim_end_matches('%'), 100.);
            hsl_to_rgb(hue(first)?, percent(second)?, percent(third)?)
        }
        ColorFormat::Hex | ColorFormat::Rgb => [
            number(first, 255.)?,
            number(second, 255.)?,
            number(third, 255.)?,
        ],
    };
    let [r, g, b] = color;
    Some((Rgba { r, g, b, a }, alpha.is_some()))
}

/// A number from 0 to `full`, or a percentage, as a part from 0 to 1.
fn number(text: &str, full: f32) -> Option<f32> {
    if text == "none" {
        return Some(0.);
    }
    let value = match text.strip_suffix('%') {
        Some(percent) => percent.parse::<f32>().ok()? / 100.,
        None => text.parse::<f32>().ok()? / full,
    };
    value.is_finite().then(|| value.clamp(0., 1.))
}

fn hue(text: &str) -> Option<f32> {
    let units = [
        ("grad", 400.),
        ("turn", 1.),
        ("rad", std::f32::consts::TAU),
        ("deg", 360.),
    ];
    let (value, full) = units
        .iter()
        .find_map(|(unit, full)| Some((text.strip_suffix(unit)?, *full)))
        .unwrap_or((text, 360.));
    let value = if value == "none" {
        0.
    } else {
        value.parse::<f32>().ok()? / full
    };
    value.is_finite().then(|| value.rem_euclid(1.))
}

/// The hue (0 to 1) and the largest and smallest channel.
fn hue_and_range(color: Rgba) -> (f32, f32, f32) {
    let max = color.r.max(color.g).max(color.b);
    let min = color.r.min(color.g).min(color.b);
    let range = max - min;
    let hue = if range <= f32::EPSILON {
        0.
    } else if max == color.r {
        ((color.g - color.b) / range).rem_euclid(6.)
    } else if max == color.g {
        (color.b - color.r) / range + 2.
    } else {
        (color.r - color.g) / range + 4.
    };
    (hue / 6., max, min)
}

fn rgb_to_hsl(color: Rgba) -> (f32, f32, f32) {
    let (hue, max, min) = hue_and_range(color);
    let lightness = (max + min) / 2.;
    let room = 1. - (2. * lightness - 1.).abs();
    let saturation = if room <= f32::EPSILON {
        0.
    } else {
        (max - min) / room
    };
    (hue, saturation, lightness)
}

fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
    let value = lightness + saturation * lightness.min(1. - lightness);
    let saturation = if value <= f32::EPSILON {
        0.
    } else {
        2. * (1. - lightness / value)
    };
    hsv_to_rgb(hue, saturation, value)
}

fn hsv_to_rgb(hue: f32, saturation: f32, value: f32) -> [f32; 3] {
    [5., 3., 1.].map(|offset: f32| {
        let k = (offset + hue * 6.) % 6.;
        value - value * saturation * k.min(4. - k).clamp(0., 1.)
    })
}

/// The position of the thumbs. It is not calculated back from the text, because grey and
/// black have no hue.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hsva {
    hue: f32,
    saturation: f32,
    value: f32,
    alpha: f32,
}

impl Hsva {
    fn from_rgba(color: Rgba, previous: Option<Self>) -> Self {
        let (hue, max, min) = hue_and_range(color);
        let saturation = if max <= f32::EPSILON {
            0.
        } else {
            (max - min) / max
        };
        let hue = match previous {
            Some(previous) if max - min <= f32::EPSILON => previous.hue,
            _ => hue,
        };
        Self {
            hue,
            saturation,
            value: max,
            alpha: color.a,
        }
    }

    fn to_rgba(self) -> Rgba {
        let [r, g, b] = hsv_to_rgb(self.hue, self.saturation, self.value);
        Rgba {
            r,
            g,
            b,
            a: self.alpha,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Area {
    Field,
    Hue,
    Alpha,
}

pub(crate) struct ColorPicker {
    editor: WeakEntity<Editor>,
    range: Range<Anchor>,
    style: ColorStyle,
    color: Hsva,
    names: bool,
    value: Entity<Editor>,
    /// The text of `value` that the picker itself wrote.
    written: String,
    invalid: bool,
    dragging: Option<Area>,
    bounds: [Rc<Cell<Bounds<Pixels>>>; 3],
    /// All changes of one picker are one step to undo.
    first_transaction: Option<TransactionId>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<DismissEvent> for ColorPicker {}

impl Focusable for ColorPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.value.focus_handle(cx)
    }
}

impl ColorPicker {
    fn new(
        editor: WeakEntity<Editor>,
        range: Range<Anchor>,
        text: String,
        (color, style): (Rgba, ColorStyle),
        names: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let value = cx.new(|cx| {
            let mut value = Editor::single_line(window, cx);
            value.set_text(text.clone(), window, cx);
            value
        });
        let value_focus = value.focus_handle(cx);
        let _subscriptions = [
            cx.subscribe_in(&value, window, |this, _, event, window, cx| {
                if matches!(event, EditorEvent::BufferEdited) {
                    this.value_edited(window, cx);
                }
            }),
            cx.on_focus_out(&value_focus, window, |_, _, _, cx| cx.emit(DismissEvent)),
        ];
        Self {
            editor,
            range,
            style,
            color: Hsva::from_rgba(color, None),
            names,
            value,
            written: text,
            invalid: false,
            dragging: None,
            bounds: Default::default(),
            first_transaction: None,
            _subscriptions,
        }
    }

    fn value_edited(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.value.read(cx).text(cx);
        if text == self.written {
            return;
        }
        self.written = text.clone();
        let read = read_color(&text, None, self.names);
        self.invalid = read.is_none();
        if let Some((color, style)) = read {
            self.color = Hsva::from_rgba(color, Some(self.color));
            self.style = style;
            self.replace_text(text.trim().to_string(), window, cx);
        }
        cx.notify();
    }

    fn set_style(&mut self, format: ColorFormat, window: &mut Window, cx: &mut Context<Self>) {
        if self.style.format != format {
            self.style = ColorStyle {
                alpha: self.style.alpha,
                ..ColorStyle::new(format)
            };
            self.write_color(window, cx);
        }
    }

    fn write_color(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.style.write(self.color.to_rgba());
        self.invalid = false;
        self.written = text.clone();
        self.value
            .update(cx, |value, cx| value.set_text(text.clone(), window, cx));
        self.replace_text(text, window, cx);
        cx.notify();
    }

    fn replace_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let range = self.range.clone();
        let first_transaction = self.first_transaction;
        let transaction = self.editor.update(cx, |editor, cx| {
            let snapshot = editor.buffer().read(cx).snapshot(cx);
            if snapshot
                .text_for_range(range.clone())
                .collect::<String>()
                .eq(&text)
            {
                return None;
            }
            let transaction = editor.transact(window, cx, |editor, _, cx| {
                editor.edit([(range, text)], cx);
            });
            if let Some(first_transaction) = first_transaction {
                editor.buffer().update(cx, |buffer, cx| {
                    buffer.group_until_transaction(first_transaction, cx)
                });
            }
            transaction
        });
        if let Ok(transaction) = transaction
            && self.first_transaction.is_none()
        {
            self.first_transaction = transaction;
        }
    }

    fn drag_to(
        &mut self,
        area: Area,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let bounds = self.bounds[area as usize].get();
        if bounds.is_empty() {
            return;
        }
        let x = ((position.x - bounds.left()) / bounds.size.width).clamp(0., 1.);
        let y = ((position.y - bounds.top()) / bounds.size.height).clamp(0., 1.);
        let previous = self.color;
        match area {
            Area::Field => {
                self.color.saturation = x;
                self.color.value = 1. - y;
            }
            // The end of the bar is the same red as its start.
            Area::Hue => self.color.hue = x.min(0.999),
            Area::Alpha => self.color.alpha = (x * 100.).round() / 100.,
        }
        if self.color != previous {
            self.write_color(window, cx);
        }
    }

    fn render_area(
        &self,
        area: Area,
        layers: Vec<AnyElement>,
        thumb: (f32, f32),
        thumb_color: Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let bounds = self.bounds[area as usize].clone();
        let dragging = self.dragging == Some(area);
        let picker = cx.entity();
        let (left, top) = thumb;
        div()
            .id(match area {
                Area::Field => "color-field",
                Area::Hue => "color-hue",
                Area::Alpha => "color-alpha",
            })
            .relative()
            .w_full()
            .h(match area {
                Area::Field => FIELD_HEIGHT,
                Area::Hue | Area::Alpha => BAR_HEIGHT,
            })
            .cursor_pointer()
            .children(layers)
            .child(
                canvas(
                    move |area_bounds, _, _| bounds.set(area_bounds),
                    move |_, _, window, _| {
                        if !dragging {
                            return;
                        }
                        window.on_mouse_event({
                            let picker = picker.clone();
                            move |event: &MouseMoveEvent, phase, window, cx| {
                                if phase.capture() {
                                    picker.update(cx, |picker, cx| {
                                        if event.dragging() {
                                            picker.drag_to(area, event.position, window, cx);
                                        } else {
                                            picker.dragging = None;
                                            cx.notify();
                                        }
                                    });
                                    cx.stop_propagation();
                                }
                            }
                        });
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                            if phase.capture() {
                                picker.update(cx, |picker, cx| {
                                    picker.dragging = None;
                                    cx.notify();
                                });
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(left))
                    .top(relative(top))
                    .ml(-THUMB_SIZE / 2.)
                    .mt(-THUMB_SIZE / 2.)
                    .size(THUMB_SIZE)
                    .rounded_full()
                    .border_2()
                    .border_color(white())
                    .bg(thumb_color)
                    .shadow_sm(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    // The value field keeps the focus.
                    window.prevent_default();
                    cx.stop_propagation();
                    this.dragging = Some(area);
                    this.drag_to(area, event.position, window, cx);
                    cx.notify();
                }),
            )
    }
}

fn gradient(angle: f32, from: Hsla, to: Hsla) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(from, 0.),
        linear_color_stop(to, 1.),
    )
    .color_space(ColorSpace::Srgb)
}

impl Render for ColorPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let color = Hsla::from(self.color.to_rgba());
        let opaque = color.alpha(1.);
        let pure = |hue: f32| hsla(hue, 1., 0.5, 1.);
        let layer = |background: Background, radius: Pixels| {
            div()
                .absolute()
                .size_full()
                .rounded(radius)
                .bg(background)
                .into_any_element()
        };
        let field_radius = px(8.);
        let bar_radius = BAR_HEIGHT / 2.;

        let field = self.render_area(
            Area::Field,
            vec![
                layer(pure(self.color.hue).into(), field_radius),
                layer(gradient(90., white(), white().alpha(0.)), field_radius),
                layer(gradient(0., black(), black().alpha(0.)), field_radius),
            ],
            (self.color.saturation, 1. - self.color.value),
            opaque,
            cx,
        );

        let segments = (0..6)
            .map(|index| {
                div()
                    .h_full()
                    .flex_1()
                    .when(index == 0, |this| this.rounded_l(bar_radius))
                    .when(index == 5, |this| this.rounded_r(bar_radius))
                    .bg(gradient(
                        90.,
                        pure(index as f32 / 6.),
                        pure((index + 1) as f32 / 6. % 1.),
                    ))
            })
            .collect::<Vec<_>>();
        let hue = self.render_area(
            Area::Hue,
            vec![
                h_flex()
                    .absolute()
                    .size_full()
                    .children(segments)
                    .into_any_element(),
            ],
            (self.color.hue, 0.5),
            pure(self.color.hue),
            cx,
        );

        let checks = |radius: Pixels| {
            [
                layer(white().into(), radius),
                layer(checkerboard(black().opacity(0.25), 4.), radius),
            ]
        };
        let alpha = self.render_area(
            Area::Alpha,
            checks(bar_radius)
                .into_iter()
                .chain([layer(gradient(90., opaque.alpha(0.), opaque), bar_radius)])
                .collect(),
            (self.color.alpha, 0.5),
            opaque,
            cx,
        );

        let focused = self.value.focus_handle(cx).is_focused(window);
        let value = h_flex()
            .gap_2()
            .child(
                div()
                    .relative()
                    .flex_none()
                    .size(px(28.))
                    .when(self.color.alpha < 1., |this| this.children(checks(px(7.))))
                    .child(layer(color.into(), px(7.)))
                    .child(
                        div()
                            .absolute()
                            .size_full()
                            .rounded(px(7.))
                            .border_1()
                            .border_color(ui::card_outline_color(cx)),
                    ),
            )
            .child(ui::card_field(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .px(px(10.))
                    .child(self.value.clone()),
                focused,
                self.invalid,
                cx,
            ));

        let colors = cx.theme().colors();
        let formats = [
            ("HEX", ColorFormat::Hex),
            ("RGB", ColorFormat::Rgb),
            ("HSL", ColorFormat::Hsl),
        ]
        .map(|(name, format)| {
            let selected = self.style.format == format;
            h_flex()
                .id(name)
                .h(px(24.))
                .px(px(11.))
                .rounded_full()
                .border_1()
                .cursor_pointer()
                .map(|this| {
                    if selected {
                        this.border_color(colors.text_accent.opacity(0.5))
                            .bg(colors.text_accent.opacity(0.18))
                    } else {
                        this.border_color(ui::card_outline_color(cx))
                            .bg(colors.element_background)
                            .hover(|this| this.bg(colors.element_hover))
                    }
                })
                .child(Label::new(name).size(LabelSize::Small).color(if selected {
                    Color::Accent
                } else {
                    Color::Default
                }))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_style(format, window, cx);
                }))
        });

        v_flex()
            .id("color-picker")
            .key_context("ColorPicker")
            .occlude()
            .w(px(252.))
            .p(px(10.))
            .gap(px(10.))
            .elevation_2(cx)
            .capture_action(cx.listener(|_, _: &Newline, _, cx| {
                cx.stop_propagation();
                cx.emit(DismissEvent);
            }))
            .on_action(cx.listener(|_, _: &menu::Confirm, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|_, _: &menu::Cancel, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(DismissEvent)))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(field)
            .child(hue)
            .child(alpha)
            .child(value)
            .child(h_flex().gap(px(6.)).children(formats))
    }
}

pub(crate) struct ColorPickerPopup {
    pub(crate) picker: Entity<ColorPicker>,
    /// The start of the colour in the text: the popup stands below it.
    pub(crate) position: Anchor,
    _dismiss: Subscription,
}

impl Editor {
    pub(crate) fn open_color_picker(
        &mut self,
        _: &OpenColorPicker,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let snapshot = self.buffer().read(cx).snapshot(cx);
        let cursor = self.selections.newest_anchor().head();
        let color = self
            .colors
            .as_ref()
            .and_then(|colors| colors.color_at(cursor, &snapshot));
        if !color.is_some_and(|(range, color)| self.deploy_color_picker(range, color, window, cx)) {
            cx.propagate();
        }
    }

    /// Opens the picker for a colour of the language server. Returns false when the text is
    /// not a colour value that can be replaced.
    pub(crate) fn deploy_color_picker(
        &mut self,
        range: Range<Anchor>,
        color: Rgba,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.read_only(cx) {
            return false;
        }
        let snapshot = self.buffer().read(cx).snapshot(cx);
        let range = snapshot.anchor_before(range.start)..snapshot.anchor_after(range.end);
        let text = snapshot.text_for_range(range.clone()).collect::<String>();
        let names = snapshot.language_at(range.start).is_some_and(|language| {
            matches!(
                language.name().as_ref(),
                "CSS" | "SCSS" | "Sass" | "Less" | "PostCSS"
            )
        });
        let Some(color) = read_color(&text, Some(color), names) else {
            return false;
        };

        self.hide_hovered_link(cx);
        crate::hover_popover::hide_hover(self, cx);
        self.hide_context_menu(window, cx);
        let position = range.start;
        let editor = cx.weak_entity();
        let picker = cx.new(|cx| ColorPicker::new(editor, range, text, color, names, window, cx));
        // As in `MouseContextMenu`: the popup is drawn after the editor, so its focus handle
        // is only part of the editor's after two frames.
        let focus_handle = picker.focus_handle(cx);
        cx.on_next_frame(window, move |_, window, cx| {
            cx.on_next_frame(window, move |_, window, cx| {
                window.focus(&focus_handle, cx);
            });
        });
        let _dismiss = cx.subscribe_in(&picker, window, |editor, picker, _, window, cx| {
            // A click on another colour closes this picker and opens the next one.
            if editor
                .color_picker
                .take_if(|popup| popup.picker == *picker)
                .is_some()
            {
                if picker.focus_handle(cx).contains_focused(window, cx) {
                    window.focus(&editor.focus_handle(cx), cx);
                }
                cx.notify();
            }
        });
        self.color_picker = Some(ColorPickerPopup {
            picker,
            position,
            _dismiss,
        });
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rewrite(text: &str) -> Option<String> {
        read_color(text, None, false).map(|(color, style)| style.write(color))
    }

    #[test]
    fn test_colors_keep_their_form() {
        for text in [
            "#f7d26e",
            "#F7D26E",
            "#f7d26e80",
            "#f7d26eff",
            "rgb(247, 210, 110)",
            "rgba(247, 210, 110, 0.5)",
            "rgb(247 210 110)",
            "rgb(247 210 110 / 0.5)",
            "hsl(43.8, 89.5%, 70%)",
            "hsla(43.8, 89.5%, 70%, 1)",
            "hsl(0 0% 100%)",
            "#000000",
        ] {
            assert_eq!(rewrite(text).as_deref(), Some(text));
        }
    }

    #[test]
    fn test_other_forms_of_the_same_color() {
        for (text, expected) in [
            ("#fc0", "#ffcc00"),
            ("#fc08", "#ffcc0088"),
            ("rgb(100%, 0%, 50%)", "rgb(255, 0, 128)"),
            ("RGBA(1,2,3,50%)", "rgba(1, 2, 3, 0.5)"),
            ("hsl(0.5turn 100% 50%)", "hsl(180 100% 50%)"),
            ("hsl(-120deg, 100%, 50%)", "hsl(240, 100%, 50%)"),
        ] {
            assert_eq!(rewrite(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn test_text_that_is_not_replaced() {
        let red = Rgba {
            r: 1.,
            g: 0.,
            b: 0.,
            a: 1.,
        };
        for text in [
            "bg-red-500",
            "0xff0000",
            "#ff00",
            "#12345",
            "#ggg",
            "rgb(var(--red) 0 0)",
            "rgb(1, 2)",
            "theme(red)",
            "",
        ] {
            let read = read_color(text, Some(red), true);
            if text == "#ff00" {
                assert_eq!(read.map(|(color, _)| color.a), Some(0.));
            } else {
                assert_eq!(read, None, "{text}");
            }
        }
        assert_eq!(read_color("red", Some(red), false), None);
        for text in ["red", "oklch(0.6 0.25 29)"] {
            let (color, style) = read_color(text, Some(red), true).expect(text);
            assert_eq!(style.write(color), "#ff0000");
        }
    }

    #[test]
    fn test_grey_keeps_the_hue_of_the_picker() {
        let blue = read_hex("0000ff").expect("a colour").0;
        let grey = read_hex("808080").expect("a colour").0;
        let picker = Hsva::from_rgba(blue, None);
        assert_eq!(Hsva::from_rgba(grey, Some(picker)).hue, picker.hue);
        assert_eq!(Hsva::from_rgba(grey, None).hue, 0.);
    }
}
