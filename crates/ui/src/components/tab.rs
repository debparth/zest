use std::cmp::Ordering;

use gpui::{AnyElement, Hsla, IntoElement, Stateful};
use smallvec::SmallVec;

use crate::prelude::*;

const START_TAB_SLOT_SIZE: Pixels = px(12.);
const END_TAB_SLOT_SIZE: Pixels = px(14.);
/// A card tab fills the row the tab bar gives it.
const CARD_TAB_HEIGHT: Pixels = px(31.);
/// The top corners of the selected card tab.
const CARD_TAB_RADIUS: Pixels = px(10.);
/// The space at the left and right of a card tab's label.
const CARD_TAB_PADDING: Pixels = px(12.);

/// The position of a [`Tab`] within a list of tabs.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum TabPosition {
    /// The tab is first in the list.
    First,

    /// The tab is in the middle of the list (i.e., it is not the first or last tab).
    ///
    /// The [`Ordering`] is where this tab is positioned with respect to the selected tab.
    Middle(Ordering),

    /// The tab is last in the list.
    Last,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum TabCloseSide {
    Start,
    End,
}

#[derive(IntoElement, RegisterComponent)]
pub struct Tab {
    div: Stateful<Div>,
    selected: bool,
    position: TabPosition,
    close_side: TabCloseSide,
    card_radius: Option<Pixels>,
    separator: bool,
    after_selected: bool,
    overlay_end_slot: bool,
    start_slot: Option<AnyElement>,
    end_slot: Option<AnyElement>,
    children: SmallVec<[AnyElement; 2]>,
}

impl Tab {
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            div: div()
                .id(id.clone())
                .debug_selector(|| format!("TAB-{}", id)),
            selected: false,
            position: TabPosition::First,
            close_side: TabCloseSide::End,
            card_radius: None,
            separator: false,
            after_selected: false,
            overlay_end_slot: false,
            start_slot: None,
            end_slot: None,
            children: SmallVec::new(),
        }
    }

    pub fn position(mut self, position: TabPosition) -> Self {
        self.position = position;
        self
    }

    pub fn close_side(mut self, close_side: TabCloseSide) -> Self {
        self.close_side = close_side;
        self
    }

    /// Draws the tab as a rounded card floating inside the tab bar rather than
    /// as a cell separated from its neighbours by hairlines.
    pub fn card_radius(mut self, radius: impl Into<Option<Pixels>>) -> Self {
        self.card_radius = radius.into();
        self
    }

    /// Card tabs only: draws a hairline between this tab and the next one.
    pub fn separator(mut self, separator: bool) -> Self {
        self.separator = separator;
        self
    }

    /// Card tabs only: the tab before this one is selected, and its foot reaches into
    /// this tab.
    pub fn after_selected(mut self, after_selected: bool) -> Self {
        self.after_selected = after_selected;
        self
    }

    /// Card tabs only: shows the end slot over the label while the tab is hovered,
    /// so no room is kept for it.
    pub fn overlay_end_slot(mut self, overlay: bool) -> Self {
        self.overlay_end_slot = overlay;
        self
    }

    pub fn start_slot<E: IntoElement>(mut self, element: impl Into<Option<E>>) -> Self {
        self.start_slot = element.into().map(IntoElement::into_any_element);
        self
    }

    pub fn end_slot<E: IntoElement>(mut self, element: impl Into<Option<E>>) -> Self {
        self.end_slot = element.into().map(IntoElement::into_any_element);
        self
    }

    pub fn content_height(cx: &App) -> Pixels {
        DynamicSpacing::Base32.px(cx) - px(1.)
    }

    pub fn container_height(cx: &App) -> Pixels {
        DynamicSpacing::Base32.px(cx)
    }
}

impl InteractiveElement for Tab {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.div.interactivity()
    }
}

impl StatefulInteractiveElement for Tab {}

impl Toggleable for Tab {
    fn toggle_state(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

impl ParentElement for Tab {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Tab {
    #[allow(refining_impl_trait)]
    fn render(self, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        let (text_color, tab_bg, _tab_hover_bg, _tab_active_bg) = match self.selected {
            false => (
                cx.theme().colors().text_muted,
                cx.theme().colors().tab_inactive_background,
                cx.theme().colors().ghost_element_hover,
                cx.theme().colors().ghost_element_active,
            ),
            true => (
                cx.theme().colors().text,
                cx.theme().colors().tab_active_background,
                cx.theme().colors().element_hover,
                cx.theme().colors().element_active,
            ),
        };

        // Floating layout: the selected card's label takes the accent colour.
        let text_color = if self.card_radius.is_some() && self.selected {
            cx.theme().colors().text_accent
        } else {
            text_color
        };

        if self.card_radius.is_some() {
            return self.render_card(text_color, tab_bg, cx);
        }

        let (start_slot, end_slot) = {
            let start_slot = h_flex()
                .size(START_TAB_SLOT_SIZE)
                .justify_center()
                .children(self.start_slot);

            let end_slot = h_flex()
                .size(END_TAB_SLOT_SIZE)
                .justify_center()
                .children(self.end_slot);

            match self.close_side {
                TabCloseSide::End => (start_slot, end_slot),
                TabCloseSide::Start => (end_slot, start_slot),
            }
        };

        let (selected, position) = (self.selected, self.position);

        self.div
            .bg(tab_bg)
            .border_color(cx.theme().colors().border)
            .h(Tab::container_height(cx))
            .map(|this| match position {
                TabPosition::First => {
                    if selected {
                        this.pl_px().border_r_1().pb_px()
                    } else {
                        this.pl_px().pr_px().border_b_1()
                    }
                }
                TabPosition::Last => {
                    if selected {
                        this.border_l_1().border_r_1().pb_px()
                    } else {
                        this.pl_px().border_b_1().border_r_1()
                    }
                }
                TabPosition::Middle(Ordering::Equal) => this.border_l_1().border_r_1().pb_px(),
                TabPosition::Middle(Ordering::Less) => this.border_l_1().pr_px().border_b_1(),
                TabPosition::Middle(Ordering::Greater) => this.border_r_1().pl_px().border_b_1(),
            })
            .cursor_pointer()
            .child(
                h_flex()
                    .group("")
                    .relative()
                    .h(Tab::content_height(cx))
                    .px(DynamicSpacing::Base04.px(cx))
                    .gap(DynamicSpacing::Base04.rems(cx))
                    .text_color(text_color)
                    .child(start_slot)
                    .children(self.children)
                    .child(end_slot),
            )
    }
}

impl Tab {
    /// The tab of the "floating" layout: the selected one stands on its card, the
    /// others are plain labels with a rounded fill while hovered.
    fn render_card(self, text_color: Hsla, tab_bg: Hsla, cx: &mut App) -> Stateful<Div> {
        let colors = cx.theme().colors();
        let edge = crate::card_outline_color(cx);
        let selected = self.selected;
        let hover_text_color = colors.text;
        let hover_bg = colors.background.blend(colors.text.opacity(0.07));
        let fill = if selected { tab_bg } else { hover_bg };
        let close_at_end = self.close_side == TabCloseSide::End;
        let overlay = self.overlay_end_slot;

        // The unsaved mark sits in the padding, opposite the close button.
        let mark = self.start_slot.map(|slot| {
            h_flex()
                .absolute()
                .top_0()
                .bottom_0()
                .w(CARD_TAB_PADDING)
                .justify_center()
                .map(|this| {
                    if close_at_end {
                        this.left_0()
                    } else {
                        this.right_0()
                    }
                })
                .child(slot)
        });
        let end_slot = self.end_slot.map(|slot| {
            if !overlay {
                return h_flex().flex_none().child(slot);
            }
            h_flex()
                .absolute()
                .top_0()
                .bottom(px(1.))
                .invisible()
                .group_hover("", |style| style.visible())
                .map(|this| {
                    let angle = if close_at_end { 90. } else { 270. };
                    let this = this.bg(gpui::linear_gradient(
                        angle,
                        gpui::linear_color_stop(fill.alpha(0.), 0.),
                        gpui::linear_color_stop(fill, 0.45),
                    ));
                    if close_at_end {
                        this.right_0()
                            .pl(px(14.))
                            .pr(px(8.))
                            .rounded_tr(CARD_TAB_RADIUS)
                    } else {
                        this.left_0()
                            .pr(px(14.))
                            .pl(px(8.))
                            .rounded_tl(CARD_TAB_RADIUS)
                    }
                })
                .child(slot)
        });
        let (leading, trailing) = if close_at_end || overlay {
            (None, end_slot)
        } else {
            (end_slot, None)
        };

        self.div
            .relative()
            .flex_none()
            .h(CARD_TAB_HEIGHT)
            .cursor_pointer()
            .when(selected, |this| {
                this.bg(tab_bg)
                    .rounded_t(CARD_TAB_RADIUS)
                    .border_t_1()
                    .border_l_1()
                    .border_r_1()
                    .border_color(edge)
                    .children(crate::tab_feet(tab_bg, edge))
            })
            // Keeps the label in place when the tab becomes the selected one.
            .when(!selected, |this| this.px(px(1.)).pt(px(1.)))
            .when(self.separator && !selected, |this| {
                this.child(
                    div()
                        .absolute()
                        .right_0()
                        .top(px(9.))
                        .bottom(px(9.))
                        .w(px(1.))
                        .bg(edge),
                )
            })
            .child(
                h_flex()
                    .group("")
                    .relative()
                    .h_full()
                    .px(CARD_TAB_PADDING)
                    .gap(px(6.))
                    .text_color(text_color)
                    .when(!selected, |this| {
                        this.hover(|style| style.text_color(hover_text_color))
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom(px(1.))
                                    .right_0()
                                    // Leaves the foot of the selected tab free.
                                    .left(if self.after_selected {
                                        crate::CARD_FOOT
                                    } else {
                                        px(0.)
                                    })
                                    .rounded_t(CARD_TAB_RADIUS)
                                    .invisible()
                                    .group_hover("", |style| style.visible())
                                    .bg(hover_bg),
                            )
                    })
                    .children(mark)
                    .children(leading)
                    .children(self.children)
                    .children(trailing),
            )
    }
}

impl Component for Tab {
    fn scope() -> ComponentScope {
        ComponentScope::Navigation
    }

    fn description() -> &'static str {
        "A tab component that can be used in a tabbed interface, \
        supporting different positions and states."
    }

    fn preview(_window: &mut Window, _cx: &mut App) -> AnyElement {
        v_flex()
            .gap_6()
            .children(vec![example_group_with_title(
                "Variations",
                vec![
                    single_example(
                        "Default",
                        Tab::new("default").child("Default Tab").into_any_element(),
                    ),
                    single_example(
                        "Selected",
                        Tab::new("selected")
                            .toggle_state(true)
                            .child("Selected Tab")
                            .into_any_element(),
                    ),
                    single_example(
                        "First",
                        Tab::new("first")
                            .position(TabPosition::First)
                            .child("First Tab")
                            .into_any_element(),
                    ),
                    single_example(
                        "Middle",
                        Tab::new("middle")
                            .position(TabPosition::Middle(Ordering::Equal))
                            .child("Middle Tab")
                            .into_any_element(),
                    ),
                    single_example(
                        "Last",
                        Tab::new("last")
                            .position(TabPosition::Last)
                            .child("Last Tab")
                            .into_any_element(),
                    ),
                ],
            )])
            .into_any_element()
    }
}
