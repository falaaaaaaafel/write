//! What the user chose about Write itself. It is the same in all windows, and the next time too.
use crate::{files::state_folder, theme::darken};
use gpui::{App, Global, WindowAppearance};
use write_session::{Appearance, Settings};

pub(crate) struct Chosen(Settings);

impl Global for Chosen {}

/// Reads what was chosen the last time, unless that was done already.
pub fn load(cx: &mut App) {
    if !cx.has_global::<Chosen>() {
        cx.set_global(Chosen(Settings::load(state_folder(cx).as_deref())));
        cx.on_text_scale_factor_change(|cx| cx.refresh_windows()).detach();
        show(cx);
    }
}

pub fn settings(cx: &App) -> Settings {
    cx.try_global::<Chosen>().map_or_else(Settings::default, |c| c.0)
}

/// Changes something. All windows hear of it.
pub fn choose(cx: &mut App, f: impl FnOnce(&mut Settings)) {
    let mut now = settings(cx);
    f(&mut now);
    now.keep(state_folder(cx).as_deref());
    cx.set_global(Chosen(now));
    show(cx);
}

/// Makes the windows look as was chosen. This is needed again when the desktop gets dark or bright.
pub fn show(cx: &mut App) {
    let now = settings(cx);
    darken(is_dark(now.appearance, cx.window_appearance()), now.dark_page);
    cx.refresh_windows();
}

fn is_dark(look: Appearance, desktop: WindowAppearance) -> bool {
    match look {
        Appearance::System => matches!(desktop, WindowAppearance::Dark | WindowAppearance::VibrantDark),
        look => look == Appearance::Dark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_as_the_desktop_unless_told_otherwise() {
        use WindowAppearance::{Dark, Light};
        let looks = [Appearance::System, Appearance::Light, Appearance::Dark];
        assert_eq!(looks.map(|l| is_dark(l, Dark)), [true, false, true]);
        assert_eq!(looks.map(|l| is_dark(l, Light)), [false, false, true]);
    }
}
