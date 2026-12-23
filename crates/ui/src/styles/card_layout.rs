use gpui::{App, Global, Pixels};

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
