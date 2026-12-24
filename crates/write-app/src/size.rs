//! How large the words and buttons of the window are. The pages are not part of this: they have the zoom.
use gpui::{App, Pixels, Size, Window};
use std::cell::Cell;

/// What can be chosen, in percent.
pub const SIZES: [u16; 6] = [100, 110, 125, 150, 175, 200];

/// The smallest window that everything fits in at the usual size.
pub const LEAST: (f32, f32) = (720.0, 480.0);

thread_local! {
    static SIZE: Cell<f32> = const { Cell::new(1.0) };
}

/// A length in the window, given for the usual size.
pub fn px(n: f32) -> Pixels {
    gpui::px(n * ratio())
}

/// How many times larger everything is than usual.
pub fn ratio() -> f32 {
    SIZE.get()
}

/// What a length would be at the usual size.
pub fn usual(p: Pixels) -> f32 {
    f32::from(p) / ratio()
}

/// Draws this window as large as was chosen, or as the desktop has it.
pub(crate) fn follow(chosen: Option<u16>, w: &Window, cx: &App) {
    let wish = chosen.map_or(cx.text_scale_factor(), |n| f32::from(n) / 100.0);
    SIZE.set(fitting(wish, w.viewport_size()));
}

/// No larger than there is room for, so that every button can still be reached.
fn fitting(wish: f32, room: Size<Pixels>) -> f32 {
    let most = (f32::from(room.width) / LEAST.0).min(f32::from(room.height) / LEAST.1);
    wish.min(most).clamp(1.0, 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn a_small_window_keeps_everything_in_reach() {
        let at = |wish, w: f32, h: f32| fitting(wish, size(gpui::px(w), gpui::px(h)));
        assert_eq!(at(1.5, 1440.0, 900.0), 1.5);
        assert_eq!(at(2.0, 1440.0, 720.0), 1.5);
        assert_eq!(at(2.0, 720.0, 480.0), 1.0);
        // Never smaller than usual, whatever the desktop says.
        assert_eq!(at(0.8, 1440.0, 900.0), 1.0);
    }
}
