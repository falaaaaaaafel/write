//! What the user chose about Write itself. It is the same in all windows, and the next time too.
use crate::files::state_folder;
use gpui::{App, Global};
use write_session::Settings;

pub(crate) struct Chosen(Settings);

impl Global for Chosen {}

/// Reads what was chosen the last time, unless that was done already.
pub fn load(cx: &mut App) {
    if !cx.has_global::<Chosen>() {
        cx.set_global(Chosen(Settings::load(state_folder(cx).as_deref())));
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
}
