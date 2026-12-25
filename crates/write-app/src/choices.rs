//! What the user chose about Write itself. It is the same in all windows, and the next time too.
use crate::{files::state_folder, theme::darken};
use gpui::{App, Global, WindowAppearance};
use write_session::{Appearance, Settings};

pub(crate) struct Chosen(Settings);

impl Global for Chosen {}

/// Whether the desktop is dark, as a window heard it last.
struct Desktop(WindowAppearance);

impl Global for Desktop {}

/// Reads what was chosen the last time, unless that was done already.
pub fn load(cx: &mut App) {
    if !cx.has_global::<Chosen>() {
        cx.set_global(Chosen(Settings::load(state_folder(cx).as_deref())));
        cx.on_text_scale_factor_change(|cx| cx.refresh_windows()).detach();
        show(cx);
    }
}

pub fn settings(cx: &App) -> Settings {
    cx.try_global::<Chosen>().map_or_else(Settings::default, |c| c.0.clone())
}

/// Changes something. All windows hear of it.
pub fn choose(cx: &mut App, f: impl FnOnce(&mut Settings)) {
    try_out(cx, f);
    settings(cx).keep(state_folder(cx).as_deref());
}

/// The same without keeping it for the next time, while the user is still choosing.
pub fn try_out(cx: &mut App, f: impl FnOnce(&mut Settings)) {
    let mut now = settings(cx);
    f(&mut now);
    cx.set_global(Chosen(now));
    show(cx);
}

/// The desktop got dark or bright.
pub fn follow(desktop: WindowAppearance, cx: &mut App) {
    cx.set_global(Desktop(desktop));
    show(cx);
}

/// Makes the windows look as was chosen.
fn show(cx: &mut App) {
    let now = settings(cx);
    let desktop = cx.try_global::<Desktop>().map_or_else(|| cx.window_appearance(), |d| d.0);
    darken(is_dark(now.appearance, desktop), now.dark_page);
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
    use crate::theme::theme;
    use gpui::TestAppContext;

    #[gpui::test]
    fn the_desktop_gets_dark_and_bright_again(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let folder = std::env::temp_dir().join(format!("write-choices-{}", std::process::id()));
            cx.set_global(crate::files::State(folder.clone()));
            follow(WindowAppearance::Dark, cx);
            assert!(theme().dark);
            choose(cx, |s| s.appearance = Appearance::Light);
            assert!(!theme().dark);
            choose(cx, |s| s.appearance = Appearance::System);
            assert!(theme().dark);
            follow(WindowAppearance::Light, cx);
            assert!(!theme().dark);
            let _ = std::fs::remove_dir_all(folder);
        });
    }

    #[test]
    fn the_window_is_as_the_desktop_unless_told_otherwise() {
        use WindowAppearance::{Dark, Light};
        let looks = [Appearance::System, Appearance::Light, Appearance::Dark];
        assert_eq!(looks.map(|l| is_dark(l, Dark)), [true, false, true]);
        assert_eq!(looks.map(|l| is_dark(l, Light)), [false, false, true]);
    }
}
