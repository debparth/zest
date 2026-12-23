use std::sync::Arc;

use gpui::{AnyElement, App, Bounds, Corners, Hsla, Role, canvas, fill, point, px, size};
use settings::{Settings as _, SettingsContent, ThemeAppearanceMode, ThemeName, ThemeSelection};
use theme::{Appearance, Theme, ThemeRegistry};
use theme_settings::{ThemeSelection as SelectedTheme, ThemeSettings};
use ui::prelude::*;
use util::ResultExt as _;

use crate::{SettingsUiFile, update_settings_file};

const CARDS_PER_ROW: usize = 4;

/// Picks `name` in the user's settings. With a light and a dark theme selected, only
/// the one of the card's own appearance changes, and a mode that is fixed to light or
/// dark follows the card. The system mode stays.
fn choose_theme(content: &mut SettingsContent, name: ThemeName, appearance: Appearance) {
    match content.theme.theme.get_or_insert_default() {
        ThemeSelection::Static(current) => *current = name,
        ThemeSelection::Dynamic { mode, light, dark } => {
            let own_mode = match appearance {
                Appearance::Light => {
                    *light = name;
                    ThemeAppearanceMode::Light
                }
                Appearance::Dark => {
                    *dark = name;
                    ThemeAppearanceMode::Dark
                }
            };
            if *mode != ThemeAppearanceMode::System {
                *mode = own_mode;
            }
        }
    }
}

/// The themes as cards with a small picture of each one, dark and light apart.
/// The design is from Kuana (Berkay Akın, Apache-2.0 / MIT).
pub fn theme_cards(cx: &App) -> AnyElement {
    let registry = ThemeRegistry::global(cx);
    let mut themes: Vec<Arc<Theme>> = registry
        .list_names()
        .iter()
        .filter_map(|name| registry.get(name).log_err())
        .collect();
    themes.sort_by_key(|theme| theme.name.to_lowercase());
    let (light, dark): (Vec<_>, Vec<_>) = themes
        .into_iter()
        .partition(|theme| theme.appearance() == Appearance::Light);

    v_flex()
        .w_full()
        .gap_4()
        .children(
            [("Dark", dark), ("Light", light)]
                .into_iter()
                .filter(|(_, themes)| !themes.is_empty())
                .map(|(title, themes)| {
                    v_flex()
                        .gap_3()
                        .child(Label::new(title).size(LabelSize::Small).color(Color::Muted))
                        .children(themes.chunks(CARDS_PER_ROW).map(|row| {
                            h_flex()
                                .w_full()
                                .gap_3()
                                .children(row.iter().map(|theme| theme_card(theme, cx)))
                                // Empty places keep the cards of a short row at the same width.
                                .children(
                                    (row.len()..CARDS_PER_ROW)
                                        .map(|_| div().flex_1().flex_basis(px(0.))),
                                )
                        }))
                }),
        )
        .into_any_element()
}

fn theme_card(theme: &Arc<Theme>, cx: &App) -> impl IntoElement + use<> {
    let name = theme.name.clone();
    let appearance = theme.appearance();
    let shown = cx.theme().name == name;
    let picked = match &ThemeSettings::get_global(cx).theme {
        SelectedTheme::Static(selected) => selected,
        SelectedTheme::Dynamic { light, dark, .. } => match appearance {
            Appearance::Light => light,
            Appearance::Dark => dark,
        },
    }
    .0
    .as_ref()
        == name.as_ref();
    let accent = cx.theme().colors().text_accent;
    let colors = theme.colors();
    let background = colors.editor_background;
    let syntax = |style: &str| -> Hsla {
        theme
            .syntax()
            .style_for_name(style)
            .and_then(|style| style.color)
            .unwrap_or(colors.text)
    };
    // Lines of "code": an indent, then the width and colour of each word.
    let code = [
        (
            0.,
            vec![
                (16., syntax("keyword")),
                (30., syntax("function")),
                (8., syntax("punctuation")),
            ],
        ),
        (
            10.,
            vec![
                (12., syntax("keyword")),
                (22., syntax("variable")),
                (34., syntax("string")),
            ],
        ),
        (10., vec![(44., syntax("comment"))]),
        (
            0.,
            vec![
                (8., syntax("punctuation")),
                (18., syntax("type")),
                (10., syntax("number")),
            ],
        ),
    ];

    v_flex()
        .id(SharedString::from(format!("theme-card-{name}")))
        .role(Role::Button)
        .aria_label(name.clone())
        .tab_index(0_isize)
        .flex_1()
        .flex_basis(px(0.))
        .min_w_0()
        .rounded(px(10.))
        .overflow_hidden()
        .border_1()
        .border_color(if shown {
            accent
        } else {
            ui::card_outline_color(cx)
        })
        .cursor_pointer()
        .hover(|style| style.border_color(accent.opacity(0.6)))
        .focus_visible(|style| style.border_color(accent))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let corners = Corners {
                        top_left: px(9.),
                        top_right: px(9.),
                        ..Default::default()
                    };
                    window.paint_quad(fill(bounds, background).corner_radii(corners));
                    let end = bounds.right() - px(10.);
                    for (row, (indent, words)) in code.iter().enumerate() {
                        let mut x = bounds.left() + px(10. + indent);
                        let y = bounds.top() + px(10. + row as f32 * 9.);
                        for &(width, color) in words {
                            let right = (x + px(width)).min(end);
                            if right <= x {
                                break;
                            }
                            let word = Bounds::new(point(x, y), size(right - x, px(4.)));
                            window.paint_quad(fill(word, color).corner_radii(px(2.)));
                            x += px(width + 4.);
                        }
                    }
                },
            )
            .w_full()
            .h(px(52.)),
        )
        .child(
            h_flex()
                .h(px(28.))
                .px_2p5()
                .gap_1p5()
                .rounded_b(px(9.))
                .bg(colors.panel_background)
                .border_t_1()
                .border_color(colors.text.opacity(0.1))
                .child(
                    div().flex_1().min_w_0().child(
                        Label::new(name.clone())
                            .size(LabelSize::Small)
                            .color(Color::Custom(colors.text))
                            .truncate(),
                    ),
                )
                .when(picked, |this| {
                    this.child(
                        Icon::new(IconName::Check)
                            .size(IconSize::Small)
                            .color(Color::Custom(colors.text_accent)),
                    )
                }),
        )
        .on_click(move |_, window, cx| {
            let theme_name = ThemeName(name.as_ref().into());
            update_settings_file(
                SettingsUiFile::User,
                Some("theme"),
                window,
                cx,
                move |content, _| choose_theme(content, theme_name, appearance),
            )
            .log_err();
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_changes_only_the_theme_of_its_appearance() {
        let mut content = SettingsContent::default();
        content.theme.theme = Some(ThemeSelection::Dynamic {
            mode: Default::default(),
            light: ThemeName("Old Light".into()),
            dark: ThemeName("Old Dark".into()),
        });
        choose_theme(&mut content, ThemeName("New".into()), Appearance::Dark);
        let Some(ThemeSelection::Dynamic { light, dark, .. }) = content.theme.theme.clone() else {
            panic!("the selection must stay dynamic");
        };
        assert_eq!((&*light.0, &*dark.0), ("Old Light", "New"));

        content.theme.theme = Some(ThemeSelection::Static(ThemeName("Old".into())));
        choose_theme(&mut content, ThemeName("New".into()), Appearance::Light);
        assert!(matches!(
            content.theme.theme,
            Some(ThemeSelection::Static(name)) if &*name.0 == "New"
        ));
    }

    #[test]
    fn test_choose_theme_makes_a_fixed_mode_follow() {
        for (before, after) in [
            (ThemeAppearanceMode::Dark, ThemeAppearanceMode::Light),
            (ThemeAppearanceMode::System, ThemeAppearanceMode::System),
        ] {
            let mut content = SettingsContent::default();
            content.theme.theme = Some(ThemeSelection::Dynamic {
                mode: before,
                light: ThemeName("One Light".into()),
                dark: ThemeName("One Dark".into()),
            });
            choose_theme(
                &mut content,
                ThemeName("Ayu Light".into()),
                Appearance::Light,
            );
            let Some(ThemeSelection::Dynamic { mode, light, dark }) = content.theme.theme else {
                panic!("the selection must stay dynamic");
            };
            assert_eq!(mode, after);
            assert_eq!(light.0.as_ref(), "Ayu Light");
            assert_eq!(dark.0.as_ref(), "One Dark");
        }
    }
}
