//! The panel with the letters that Arabic words are written with in Latin script. It lies over the pages, and one goes on
//! typing while it is there.
use crate::{
    act::Act,
    kit::{press_told, strong, tiny},
    size::px,
    theme::{floating, theme},
};
use gpui::{Div, FocusHandle, IntoElement, MouseButton, Role, div, prelude::*};

/// A small and a capital letter, and the Arabic one that they stand for.
type Letter = (&'static str, &'static str, &'static str);

/// Those of the Indonesian guideline of 1987, which most books in other languages have too.
const USUAL: [Letter; 12] = [
    ("ā", "Ā", "ا"),
    ("ī", "Ī", "ي"),
    ("ū", "Ū", "و"),
    ("ḥ", "Ḥ", "ح"),
    ("ṣ", "Ṣ", "ص"),
    ("ḍ", "Ḍ", "ض"),
    ("ṭ", "Ṭ", "ط"),
    ("ẓ", "Ẓ", "ظ"),
    ("ṡ", "Ṡ", "ث"),
    ("ż", "Ż", "ذ"),
    ("ʿ", "", "ع"),
    ("ʾ", "", "ء"),
];

/// Those that only other ways of writing have.
const OTHERS: [Letter; 6] =
    [("ṯ", "Ṯ", "ث"), ("ḏ", "Ḏ", "ذ"), ("ǧ", "Ǧ", "ج"), ("ḫ", "Ḫ", "خ"), ("š", "Š", "ش"), ("ġ", "Ġ", "غ")];

const WIDE: f32 = 34.0;

fn key(letter: &'static str, stands_for: &'static str) -> impl IntoElement {
    let t = theme();
    let tip = format!("{letter} for {stands_for}");
    // These two are only small signs, and one the mirror of the other. By themselves they are not read aloud.
    let (size, said) = match letter {
        "ʿ" => (27.0, "ʿ ain"),
        "ʾ" => (27.0, "ʾ hamza"),
        _ => (17.0, letter),
    };
    press_told(letter, letter.into(), tip.clone().into(), Act::Type(letter), true)
        .aria_label(said)
        .aria_description(tip)
        .w(px(WIDE))
        .h(px(42.0))
        .rounded(px(10.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .hover(|s| s.bg(t.hover))
        .active(|s| s.bg(t.press))
        .child(div().text_size(px(size)).line_height(px(21.0)).child(letter))
        .child(div().text_size(px(11.0)).line_height(px(15.0)).text_color(t.quiet).child(stands_for))
}

fn row(letters: impl Iterator<Item = (&'static str, &'static str)>) -> Div {
    div().flex().children(letters.map(|(letter, stands_for)| key(letter, stands_for)))
}

/// The panel. `focus` is that of all of it.
pub fn panel(focus: &FocusHandle) -> impl IntoElement {
    let t = theme();
    let small = |all: &'static [Letter]| all.iter().map(|l| (l.0, l.2));
    let capital = |all: &'static [Letter]| all.iter().filter(|l| !l.1.is_empty()).map(|l| (l.1, l.2));
    let head = div().flex().items_center().justify_between().child(strong(div()).child("Transliteration")).child(tiny(
        "x",
        "Close Transliteration",
        Act::CloseTransliteration,
        true,
    ));
    div()
        .id("transliteration")
        .track_focus(focus)
        .role(Role::Toolbar)
        .aria_label("Transliteration")
        // The arrows lead through it as through the ribbon.
        .key_context("Ribbon")
        .occlude()
        .border_1()
        .border_color(gpui::transparent_black())
        .focus_visible(|s| s.border_color(t.chosen_edge))
        .p(px(13.0))
        .rounded(px(24.0))
        .bg(t.surface)
        .shadow(floating())
        .flex()
        .flex_col()
        .gap(px(4.0))
        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
        .child(head)
        .child(row(small(&USUAL)))
        .child(row(capital(&USUAL)))
        .child(div().pt(px(8.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(t.quiet).child("Other systems"))
        .child(row(small(&OTHERS).chain(capital(&OTHERS))))
}
