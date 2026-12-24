//! How large the words and buttons of the window are. The pages are not part of this: they have the zoom.
//! Whatever is drawn on them, or lies where they are, is in `gpui::px`, and all else is in the `px` of this.
use crate::choices::settings;
use gpui::{
    App, Canvas, MouseDownEvent, MouseEvent, MouseMoveEvent, MouseUpEvent, Pixels, ScrollEvent, Size, Window, canvas,
};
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
pub(crate) fn follow(w: &Window, cx: &App) {
    SIZE.set(fitting(wish(settings(cx).size, cx.text_scale_factor()), w.viewport_size()));
}

/// Another window may have another size. This has to be the first thing in the window, so that whatever
/// listens to the mouse finds the size of its own window.
pub(crate) fn keeper() -> Canvas<()> {
    fn keep<E: MouseEvent>(w: &mut Window) {
        w.on_mouse_event(|_: &E, phase, w, cx| {
            if phase.capture() {
                follow(w, cx);
            }
        });
    }
    canvas(
        |_, _, _| (),
        |_, (), w, _| {
            keep::<MouseDownEvent>(w);
            keep::<MouseMoveEvent>(w);
            keep::<MouseUpEvent>(w);
            keep::<ScrollEvent>(w);
        },
    )
}

fn wish(chosen: Option<u16>, desktop: f32) -> f32 {
    chosen.map_or(desktop, |n| f32::from(n) / 100.0)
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
    fn what_was_chosen_goes_before_the_desktop() {
        assert_eq!(wish(None, 1.25), 1.25);
        assert_eq!(wish(Some(100), 1.25), 1.0);
        assert_eq!(wish(Some(150), 1.0), 1.5);
    }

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
