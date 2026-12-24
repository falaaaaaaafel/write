//! The colours of a document on a dark page. White paper gets dark and black letters get bright, and what
//! is between keeps its hue and how well it can be told from the paper.
use crate::theme::{brightness, from_oklab, oklab};
use std::{cell::RefCell, collections::HashMap};
use write_doc::format::Rgb;

/// The paper: how much light it gives back, and how it is written.
const PAPER: f32 = 0.0131;
pub const NIGHT: Rgb = Rgb(30, 30, 30);
/// The contrast that black letters have on white paper, and what is left of it here. Up to `KEPT` it stays
/// what it was.
const BLACK: f32 = 21.0;
const LEFT: f32 = 15.0;
const KEPT: f32 = 7.0;

/// What becomes of a colour.
pub fn night(c: Rgb) -> Rgb {
    thread_local!(static KNOWN: RefCell<HashMap<Rgb, Rgb>> = RefCell::default());
    KNOWN.with_borrow_mut(|k| *k.entry(c).or_insert_with(|| turned(c)))
}

fn turned(c: Rgb) -> Rgb {
    let lines = [c.0, c.1, c.2].map(|v| f32::from(v) / 255.0);
    let was = 1.05 / (brightness(lines) + 0.05);
    let contrast = if was <= KEPT { was } else { KEPT * (was / KEPT).powf((LEFT / KEPT).ln() / (BLACK / KEPT).ln()) };
    let want = contrast * (PAPER + 0.05) - 0.05;
    let [_, a, b] = oklab(lines);
    // The strongest colour of this hue that there is with that brightness.
    let mut best = [0.0; 3];
    for part in (0..=20).rev().map(|n| n as f32 / 20.0) {
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..18 {
            let mid = (low + high) / 2.0;
            best = from_oklab([mid, a * part, b * part]);
            if brightness(best.map(|v| v.clamp(0.0, 1.0))) < want { low = mid } else { high = mid }
        }
        if best.iter().all(|v| (-0.002..=1.002).contains(v)) {
            break;
        }
    }
    let [r, g, b] = best.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    Rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{color, contrast};

    fn on_paper(c: Rgb) -> (f32, f32) {
        (contrast(color(c), color(Rgb(255, 255, 255))), contrast(color(night(c)), color(NIGHT)))
    }

    #[test]
    fn paper_gets_dark_and_letters_get_bright() {
        assert_eq!(night(Rgb(255, 255, 255)), NIGHT);
        let Rgb(r, g, b) = night(Rgb(0, 0, 0));
        assert!(r >= 240 && r == g && g == b, "{r} {g} {b}");
        // Red stays red, and a pale yellow gets a dark one.
        let hue = |c: Rgb| {
            let [_, a, b] = oklab([c.0, c.1, c.2].map(|v| f32::from(v) / 255.0));
            b.atan2(a).to_degrees()
        };
        for c in [Rgb(255, 0, 0), Rgb(0x1f, 0x4e, 0x79), Rgb(255, 242, 204), Rgb(0, 176, 80)] {
            let away = (hue(c) - hue(night(c))).rem_euclid(360.0);
            assert!(away.min(360.0 - away) < 8.0, "{c:?} became {:?}", night(c));
        }
    }

    #[test]
    fn what_could_be_read_still_can() {
        for i in 0..16u32.pow(3) {
            let c = Rgb((i % 16 * 17) as u8, (i / 16 % 16 * 17) as u8, (i / 256 * 17) as u8);
            let (was, now) = on_paper(c);
            assert!((now - was).abs() < 0.25 + was * 0.03 || (was > KEPT && now > KEPT - 0.3), "{c:?}: {was} to {now}");
        }
        // Letters on a colour of their own, as in the head of a table.
        for (letters, ground) in [
            (Rgb(255, 255, 255), Rgb(0x2f, 0x54, 0x96)),
            (Rgb(255, 255, 255), Rgb(0, 0, 0)),
            (Rgb(0, 0, 0), Rgb(0xd9, 0xe2, 0xf3)),
            (Rgb(0, 0, 0), Rgb(255, 255, 0)),
            (Rgb(0x1f, 0x38, 0x64), Rgb(0xff, 0xe5, 0x99)),
        ] {
            let now = contrast(color(night(letters)), color(night(ground)));
            assert!(now >= 4.5, "{letters:?} on {ground:?}: {now}");
        }
    }
}
