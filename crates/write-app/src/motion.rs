//! Movement in the window. It is short, it shows where something comes from, and there is none for those
//! who asked their system for less of it. Text and the caret never move this way.
use crate::size::px;
use crate::theme::theme;
use gpui::{Animation, AnimationElement, AnimationExt, App, ElementId, IntoElement, SpringConfig, SpringState, Styled};
use std::time::{Duration, Instant};

/// How long it takes the ground of the window to get another colour.
pub const GROUND: Duration = Duration::from_millis(250);

/// Fast at first, and slow where it comes to rest.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Where something new comes from.
#[derive(Clone, Copy)]
pub enum From {
    /// From the button above it.
    Above,
    Below,
}

/// Lets something come into sight.
pub fn appear<E: Styled + IntoElement + 'static>(id: impl Into<ElementId>, from: From, e: E) -> AnimationElement<E> {
    let (way, long) = match from {
        From::Above => (-8.0, 150),
        From::Below => (12.0, 220),
    };
    let animation = Animation::new(Duration::from_millis(long)).with_easing(ease_out);
    e.with_animation(id, animation, move |e, part| e.opacity(part).top(px(way * (1.0 - part))))
}

/// Darkens what is behind something new, while that comes into sight.
pub fn dim<E: Styled + IntoElement + 'static>(e: E) -> AnimationElement<E> {
    let animation = Animation::new(Duration::from_millis(220)).with_easing(ease_out);
    e.with_animation("dim", animation, |e, part| e.bg(theme().veil.opacity(part)))
}

/// For small things that slide, such as a thumb. It comes to rest in a quarter of a second and does not
/// swing back.
pub const SPRING: SpringConfig = SpringConfig::new(900.0, 60.0, 1.0);

/// Something with a place and a width that slides to where it is sent. Sent elsewhere on its way, it
/// turns without a jump.
#[derive(Default)]
pub struct Slide {
    /// What it stands at or goes to.
    to: Option<usize>,
    now: [SpringState; 2],
    seen: Option<Instant>,
}

impl Slide {
    /// Where it is at this moment, and whether it has further to go. When `still` is set it does not slide.
    pub fn at(&mut self, to: usize, place: [f32; 2], time: Instant, still: bool) -> ([f32; 2], bool) {
        let moving = self.seen.is_some();
        let sent = self.to.is_some_and(|old| old != to);
        self.to = Some(to);
        if still || !(moving || sent) {
            // Whatever is around it got another size, or it has just come up.
            self.now = place.map(|position| SpringState { position, velocity: 0.0 });
            self.seen = None;
            return (place, false);
        }
        let past = self.seen.map_or(0.0, |s| time.saturating_duration_since(s).as_secs_f32());
        for (now, target) in self.now.iter_mut().zip(place) {
            *now = SPRING.step(*now, target, past);
        }
        let there = self.now.iter().zip(place).all(|(now, target)| SPRING.is_settled(*now, target, 0.25));
        self.seen = (!there).then_some(time);
        if there { (place, false) } else { (self.now.map(|s| s.position), true) }
    }
}

/// Takes over what the system says about movement, also when that changes.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub fn follow_system(cx: &App) {
    use ashpd::desktop::settings::{ReducedMotion, Settings};
    use futures_util::StreamExt;

    async fn less(s: &Settings) -> bool {
        // Desktops had a setting of their own before there was one for all of them.
        let gnome = s.read::<bool>("org.gnome.desktop.interface", "enable-animations").await;
        let kde = s.read::<String>("org.kde.kdeglobals.KDE", "AnimationDurationFactor").await;
        matches!(s.reduced_motion().await, Ok(ReducedMotion::ReducedMotion))
            || matches!(gnome, Ok(false))
            || kde.is_ok_and(|k| k.trim().parse() == Ok(0.0_f32))
    }

    cx.spawn(async move |cx| {
        // Without the service that knows the settings there is nothing to follow.
        let Ok(settings) = Settings::new().await else { return };
        let mut now = less(&settings).await;
        cx.update(|cx| cx.set_reduce_motion(now));
        let Ok(mut changes) = settings.receive_setting_changed().await else { return };
        while changes.next().await.is_some() {
            let new = less(&settings).await;
            if new != now {
                now = new;
                cx.update(|cx| cx.set_reduce_motion(now));
            }
        }
    })
    .detach();
}

#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
pub fn follow_system(_: &App) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thumb_slides_and_can_turn_back() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut s = Slide::default();
        // It does not come sliding in when the window opens, nor when the window gets another size.
        assert_eq!(s.at(0, [10.0, 50.0], at(0), false), ([10.0, 50.0], false));
        assert_eq!(s.at(0, [30.0, 50.0], at(5000), false), ([30.0, 50.0], false));
        // The first frame of the way is where it was, however long it stood there.
        assert_eq!(s.at(1, [130.0, 80.0], at(90_000), false), ([30.0, 50.0], true));
        let ([half, _], on) = s.at(1, [130.0, 80.0], at(90_060), false);
        assert!(on && 60.0 < half && half < 110.0, "{half}");
        // It turns from where it is.
        let ([back, _], on) = s.at(0, [30.0, 50.0], at(90_061), false);
        assert!(on && (back - half).abs() < 3.0, "{half} to {back}");
        let (last, on) = s.at(0, [30.0, 50.0], at(90_500), false);
        assert_eq!((last, on), ([30.0, 50.0], false));
        // It is never longer on its way than a quarter of a second and a bit.
        s.at(1, [130.0, 80.0], at(100_000), false);
        assert!(!s.at(1, [130.0, 80.0], at(100_300), false).1);
        // Those who asked for less movement see none.
        assert_eq!(s.at(0, [30.0, 50.0], at(200_000), true), ([30.0, 50.0], false));
    }
}
