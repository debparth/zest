use gpui::{Action as _, AnyElement, FontWeight};
use ui::{KeyBinding, TintColor, Vector, VectorName, WithScrollbar as _, prelude::*};
use workspace::FloatingLayout;

use crate::{Finish, Onboarding, basics_page::render_step};

struct Step {
    name: &'static str,
    title: &'static str,
    description: &'static str,
}

/// The first-start page of the floating layout, one step at a time.
const STEPS: [Step; 5] = [
    Step {
        name: "Theme",
        title: "Choose a theme",
        description: "Click a theme to use it.",
    },
    Step {
        name: "Layout",
        title: "Choose a layout",
        description: "How the panels and the editor sit together.",
    },
    Step {
        name: "Keymap",
        title: "Choose your shortcuts",
        description: "Use the shortcuts of the editor you know.",
    },
    Step {
        name: "Agents",
        title: "Set up agents",
        description: "Agents write and change code with you. You can skip this step.",
    },
    Step {
        name: "Import",
        title: "Import and privacy",
        description: "Take your settings with you, and choose what Zest can do and send.",
    },
];

fn column() -> Div {
    v_flex()
        .min_w_0()
        .w_full()
        .max_w(rems_from_px(996_f32))
        .mx_auto()
        .px_12()
}

impl Onboarding {
    fn go_to_step(&mut self, step: usize, cx: &mut Context<Self>) {
        self.step = step.min(STEPS.len() - 1);
        self.scroll_handle.set_offset(Default::default());
        cx.notify();
    }

    pub(crate) fn render_steps(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let step = &STEPS[self.step];
        let is_last = self.step + 1 == STEPS.len();

        v_flex()
            .size_full()
            .child(
                column()
                    .flex_none()
                    .pt_10()
                    .gap_7()
                    .child(self.render_header(cx))
                    .child(self.render_step_bar(cx))
                    .child(
                        v_flex()
                            .gap_1()
                            .child(Headline::new(step.title).size(HeadlineSize::Small))
                            .child(
                                Label::new(step.description)
                                    .size(LabelSize::Small)
                                    .color(Color::Muted),
                            ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .vertical_scrollbar_for(&self.scroll_handle, window, cx)
                    .child(
                        div()
                            .id("step-content")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll_handle)
                            .child(column().py_6().child(render_step(
                                self.step,
                                &self.user_store,
                                cx,
                            ))),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .h_px()
                    .bg(ui::card_outline_color(cx)),
            )
            .child(
                column().flex_none().py_4().child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .child(
                            Button::new("all-settings", "All Settings…")
                                .style(ButtonStyle::Outlined)
                                .size(ButtonSize::Large)
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(
                                        zed_actions::OpenSettings.boxed_clone(),
                                        cx,
                                    );
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .when(!is_last, |this| {
                                    this.child(
                                        Button::new("skip-setup", "Skip")
                                            .size(ButtonSize::Large)
                                            .key_binding(KeyBinding::for_action_in(
                                                &Finish,
                                                &self.focus_handle,
                                                cx,
                                            ))
                                            .on_click(|_, window, cx| {
                                                window.dispatch_action(Finish.boxed_clone(), cx);
                                            }),
                                    )
                                })
                                .when(self.step > 0, |this| {
                                    this.child(
                                        Button::new("previous-step", "Back")
                                            .style(ButtonStyle::Outlined)
                                            .size(ButtonSize::Large)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.go_to_step(this.step - 1, cx);
                                            })),
                                    )
                                })
                                .child(
                                    Button::new(
                                        "next-step",
                                        if is_last { "Finish" } else { "Continue" },
                                    )
                                    .style(ButtonStyle::Tinted(TintColor::Accent))
                                    .size(ButtonSize::Large)
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            if is_last {
                                                window.dispatch_action(Finish.boxed_clone(), cx);
                                            } else {
                                                this.go_to_step(this.step + 1, cx);
                                            }
                                        },
                                    )),
                                ),
                        ),
                ),
            )
            .into_any_element()
    }

    fn render_header(&self, cx: &App) -> impl IntoElement + use<> {
        h_flex()
            .gap_4()
            .child(
                h_flex()
                    .flex_none()
                    .size(px(54.))
                    .justify_center()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(ui::card_outline_color(cx))
                    .when_some(FloatingLayout::get(cx), |this, layout| {
                        this.bg(layout.canvas_background(cx))
                    })
                    .child(
                        Vector::square(VectorName::ZestMark, rems_from_px(36_f32))
                            .color(Color::Accent),
                    ),
            )
            .child(
                v_flex()
                    .child(Headline::new("Welcome to Zest").size(HeadlineSize::Large))
                    .child(
                        Label::new(
                            "A few choices to start. You can change them later in Settings.",
                        )
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                    ),
            )
    }

    fn render_step_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = cx.theme().colors();
        let (accent, on_accent) = (colors.text_accent, colors.editor_background);
        let (line, hover) = (ui::card_outline_color(cx), colors.element_hover);

        let mut bar = h_flex().w_full().gap_3();
        for (index, step) in STEPS.iter().enumerate() {
            let is_current = index == self.step;
            let is_done = index < self.step;
            if index > 0 {
                bar = bar.child(div().flex_1().h_px().bg(line));
            }
            bar = bar.child(
                h_flex()
                    .id(step.name)
                    .role(gpui::Role::Tab)
                    .aria_label(step.name)
                    .aria_selected(is_current)
                    .flex_none()
                    .gap_2()
                    .pr_2()
                    .rounded_full()
                    .cursor_pointer()
                    .hover(|style| style.bg(hover))
                    .child(
                        h_flex()
                            .size(px(24.))
                            .justify_center()
                            .rounded_full()
                            .border_1()
                            .border_color(if is_current || is_done { accent } else { line })
                            .when(is_current, |this| this.bg(accent))
                            .child(if is_done {
                                Icon::new(IconName::Check)
                                    .size(IconSize::XSmall)
                                    .color(Color::Accent)
                                    .into_any_element()
                            } else {
                                Label::new((index + 1).to_string())
                                    .size(LabelSize::Small)
                                    .weight(FontWeight::MEDIUM)
                                    .color(if is_current {
                                        Color::Custom(on_accent)
                                    } else {
                                        Color::Muted
                                    })
                                    .into_any_element()
                            }),
                    )
                    .child(Label::new(step.name).color(if is_current {
                        Color::Default
                    } else {
                        Color::Muted
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| this.go_to_step(index, cx))),
            );
        }
        bar
    }
}
