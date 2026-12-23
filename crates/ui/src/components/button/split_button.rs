use gpui::{
    AnyElement, App, BoxShadow, ParentElement, RenderOnce, Styled, Window, div, hsla, prelude::*,
    px,
};

use theme::ActiveTheme;

use crate::{Divider, ElevationIndex, card_radius, prelude::*};

use super::ButtonLike;

#[derive(Clone, Copy, PartialEq)]
pub enum SplitButtonStyle {
    Filled,
    Outlined,
    Transparent,
}

pub enum SplitButtonKind {
    Button(Button),
    ButtonLike(ButtonLike),
    IconButton(IconButton),
}

impl From<Button> for SplitButtonKind {
    fn from(button: Button) -> Self {
        Self::Button(button)
    }
}

impl From<IconButton> for SplitButtonKind {
    fn from(icon_button: IconButton) -> Self {
        Self::IconButton(icon_button)
    }
}

impl From<ButtonLike> for SplitButtonKind {
    fn from(button_like: ButtonLike) -> Self {
        Self::ButtonLike(button_like)
    }
}

/// /// A button with two parts: a primary action on the left and a secondary action on the right.
///
/// The left side is a [`ButtonLike`] with the main action, while the right side can contain
/// any element (typically a dropdown trigger or similar).
///
/// The two sections are visually separated by a divider, but presented as a unified control.
#[derive(IntoElement)]
pub struct SplitButton {
    left: SplitButtonKind,
    right: AnyElement,
    style: SplitButtonStyle,
    accent: bool,
}

impl SplitButton {
    pub fn new(left: impl Into<SplitButtonKind>, right: AnyElement) -> Self {
        Self {
            left: left.into(),
            right,
            style: SplitButtonStyle::Filled,
            accent: false,
        }
    }

    pub fn style(mut self, style: SplitButtonStyle) -> Self {
        self.style = style;
        self
    }

    /// Marks the primary action of a view: tinted with the accent in the floating layout.
    pub fn accent(mut self) -> Self {
        self.accent = true;
        self
    }
}

impl RenderOnce for SplitButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_filled_or_outlined = matches!(
            self.style,
            SplitButtonStyle::Filled | SplitButtonStyle::Outlined
        );

        let floating = card_radius(cx).is_some();
        let accent = floating && self.accent;
        let colors = cx.theme().colors();
        let outline_color = if accent {
            colors.text_accent.opacity(0.45)
        } else if floating {
            colors.text.opacity(0.14)
        } else {
            colors.border.opacity(0.8)
        };
        let outline = BoxShadow::new(px(0.), px(0.), outline_color)
            .spread_radius(px(1.))
            .inset();

        h_flex()
            .when(is_filled_or_outlined, |this| {
                this.relative()
                    .rounded_sm()
                    .when(floating, |this| this.rounded(px(13.)))
            })
            .when(self.style == SplitButtonStyle::Transparent, |this| {
                this.gap_px()
            })
            .child(div().flex_grow_1().child(match self.left {
                SplitButtonKind::Button(button) => button.into_any_element(),
                SplitButtonKind::ButtonLike(button) => button.into_any_element(),
                SplitButtonKind::IconButton(icon) => icon.into_any_element(),
            }))
            .child(
                Divider::vertical()
                    .when(is_filled_or_outlined, |s| {
                        s.h_auto().self_stretch().color(crate::DividerColor::Border)
                    })
                    .when(floating, |s| s.color(crate::DividerColor::BorderVariant)),
            )
            .child(self.right)
            .when(is_filled_or_outlined, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded_sm()
                        .when(floating, |this| this.rounded(px(13.)))
                        .shadow(vec![outline]),
                )
            })
            .when(self.style == SplitButtonStyle::Filled && floating, |this| {
                this.bg(if accent {
                    cx.theme().colors().element_selected
                } else {
                    cx.theme().colors().element_background
                })
            })
            .when(
                self.style == SplitButtonStyle::Filled && !floating,
                |this| {
                    this.bg(ElevationIndex::Surface.on_elevation_bg(cx))
                        .shadow(vec![BoxShadow::new(
                            px(0.),
                            px(1.),
                            hsla(0.0, 0.0, 0.0, 0.16),
                        )])
                },
            )
    }
}
