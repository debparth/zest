use gpui::{AnyElement, MouseButton, ScrollHandle};
use smallvec::SmallVec;

use crate::Tab;
use crate::prelude::*;

#[derive(IntoElement, RegisterComponent)]
pub struct TabBar {
    id: ElementId,
    start_children: SmallVec<[AnyElement; 2]>,
    children: SmallVec<[AnyElement; 2]>,
    end_children: SmallVec<[AnyElement; 2]>,
    scroll_handle: Option<ScrollHandle>,
    card_gap: Option<Pixels>,
    row_height: Option<Pixels>,
    insets: (Pixels, Pixels),
}

impl TabBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            start_children: SmallVec::new(),
            children: SmallVec::new(),
            end_children: SmallVec::new(),
            scroll_handle: None,
            card_gap: None,
            row_height: None,
            insets: (px(0.), px(0.)),
        }
    }

    /// Lays the bar out for tabs drawn as cards: the bar is transparent, the
    /// hairlines are dropped, the tabs sit at the bottom of the row and are
    /// separated by `gap`.
    pub fn card_gap(mut self, gap: impl Into<Option<Pixels>>) -> Self {
        self.card_gap = gap.into();
        self
    }

    /// Overrides the height of the bar, which defaults to one tab container.
    pub fn row_height(mut self, height: impl Into<Option<Pixels>>) -> Self {
        self.row_height = height.into();
        self
    }

    /// Extra padding at the left and right end of the bar.
    pub fn insets(mut self, left: Pixels, right: Pixels) -> Self {
        self.insets = (left, right);
        self
    }

    pub fn track_scroll(mut self, scroll_handle: &ScrollHandle) -> Self {
        self.scroll_handle = Some(scroll_handle.clone());
        self
    }

    pub fn start_children_mut(&mut self) -> &mut SmallVec<[AnyElement; 2]> {
        &mut self.start_children
    }

    pub fn start_child(mut self, start_child: impl IntoElement) -> Self
    where
        Self: Sized,
    {
        self.start_children_mut()
            .push(start_child.into_element().into_any());
        self
    }

    pub fn start_children(
        mut self,
        start_children: impl IntoIterator<Item = impl IntoElement>,
    ) -> Self
    where
        Self: Sized,
    {
        self.start_children_mut().extend(
            start_children
                .into_iter()
                .map(|child| child.into_any_element()),
        );
        self
    }

    pub fn end_children_mut(&mut self) -> &mut SmallVec<[AnyElement; 2]> {
        &mut self.end_children
    }

    pub fn end_child(mut self, end_child: impl IntoElement) -> Self
    where
        Self: Sized,
    {
        self.end_children_mut()
            .push(end_child.into_element().into_any());
        self
    }

    pub fn end_children(mut self, end_children: impl IntoIterator<Item = impl IntoElement>) -> Self
    where
        Self: Sized,
    {
        self.end_children_mut().extend(
            end_children
                .into_iter()
                .map(|child| child.into_any_element()),
        );
        self
    }
}

impl ParentElement for TabBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for TabBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let card_gap = self.card_gap;
        let height = self.row_height.unwrap_or_else(|| Tab::container_height(cx));
        let (mut left_inset, right_inset) = self.insets;
        // The first card tab, with its foot, starts after the rounded corner of the card.
        if card_gap.is_some() && self.start_children.is_empty() {
            left_inset = left_inset.max(px(12.));
        }
        let bar_background = if card_gap.is_some() {
            gpui::transparent_black()
        } else {
            cx.theme().colors().tab_bar_background
        };

        div()
            .id(self.id)
            .group("tab_bar")
            .flex()
            .flex_none()
            .w_full()
            .h(height)
            .pl(left_inset)
            .pr(right_inset)
            .bg(bar_background)
            .when(!self.start_children.is_empty(), |this| {
                this.child(
                    h_flex()
                        .flex_none()
                        .gap(DynamicSpacing::Base04.rems(cx))
                        .px(DynamicSpacing::Base06.rems(cx))
                        .when(card_gap.is_none(), |this| {
                            this.border_b_1()
                                .border_r_1()
                                .border_color(cx.theme().colors().border)
                        })
                        .children(self.start_children),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h_full()
                    .overflow_x_hidden()
                    .when(card_gap.is_none(), |this| {
                        this.child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full()
                                .border_b_1()
                                .border_color(cx.theme().colors().border),
                        )
                    })
                    .child(
                        h_flex()
                            .id("tabs")
                            .flex_grow_1()
                            .h_full()
                            .overflow_x_scroll()
                            .when_some(card_gap, |this, gap| {
                                this.gap(gap)
                                    // Room for the foot of the first tab, which would be clipped.
                                    .pl(crate::CARD_FOOT)
                                    .items_end()
                                    // Keeps a tab drag from moving the window under the bar.
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                            })
                            .when_some(self.scroll_handle, |cx, scroll_handle| {
                                cx.track_scroll(&scroll_handle)
                            })
                            .children(self.children),
                    ),
            )
            .when(!self.end_children.is_empty(), |this| {
                this.child(
                    h_flex()
                        .flex_none()
                        .gap(DynamicSpacing::Base04.rems(cx))
                        .px(DynamicSpacing::Base06.rems(cx))
                        .when(card_gap.is_none(), |this| {
                            this.border_color(cx.theme().colors().border)
                                .border_b_1()
                                .border_l_1()
                        })
                        .children(self.end_children),
                )
            })
    }
}

impl Component for TabBar {
    fn scope() -> ComponentScope {
        ComponentScope::Navigation
    }

    fn name() -> &'static str {
        "TabBar"
    }

    fn description() -> &'static str {
        "A horizontal bar containing tabs for navigation between different views \
        or sections."
    }

    fn preview(_window: &mut Window, _cx: &mut App) -> AnyElement {
        v_flex()
            .gap_6()
            .children(vec![
                example_group_with_title(
                    "Basic Usage",
                    vec![
                        single_example(
                            "Empty TabBar",
                            TabBar::new("empty_tab_bar").into_any_element(),
                        ),
                        single_example(
                            "With Tabs",
                            TabBar::new("tab_bar_with_tabs")
                                .child(Tab::new("tab1"))
                                .child(Tab::new("tab2"))
                                .child(Tab::new("tab3"))
                                .into_any_element(),
                        ),
                    ],
                ),
                example_group_with_title(
                    "With Start and End Children",
                    vec![single_example(
                        "Full TabBar",
                        TabBar::new("full_tab_bar")
                            .start_child(Button::new("start_button", "Start"))
                            .child(Tab::new("tab1"))
                            .child(Tab::new("tab2"))
                            .child(Tab::new("tab3"))
                            .end_child(Button::new("end_button", "End"))
                            .into_any_element(),
                    )],
                ),
            ])
            .into_any_element()
    }
}
