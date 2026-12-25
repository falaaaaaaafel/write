//! Citations and entries of lists in the window, with the looks that their style gives them.
use crate::{size::px, theme::on_page};
use gpui::{Div, FontStyle, FontWeight, HighlightStyle, SharedString, StyledText, UnderlineStyle, div, prelude::*};
use write_cite::Run;

/// Only the words.
pub fn plain(runs: &[Run]) -> SharedString {
    runs.iter().map(|r| r.text.as_str()).collect::<String>().into()
}

/// The sign for a digit above the line.
fn raised(c: char) -> char {
    match c {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4'..='9' => char::from_u32(0x2070 + c as u32 - '0' as u32).unwrap_or(c),
        '-' | '–' => '⁻',
        '(' => '⁽',
        ')' => '⁾',
        _ => c,
    }
}

/// The words with their looks. Letters in small capitals show as capitals.
pub fn words(runs: &[Run]) -> StyledText {
    let (mut text, mut looks) = (String::new(), Vec::new());
    for r in runs {
        let from = text.len();
        match (r.looks.raised, r.looks.small_caps) {
            (true, _) => text.extend(r.text.chars().map(raised)),
            (_, true) => text.push_str(&r.text.to_uppercase()),
            _ => text.push_str(&r.text),
        }
        let look = HighlightStyle {
            font_style: r.looks.italic.then_some(FontStyle::Italic),
            font_weight: r.looks.bold.then_some(FontWeight::BOLD),
            underline: r.looks.underline.then(|| UnderlineStyle { thickness: gpui::px(1.0), ..Default::default() }),
            ..HighlightStyle::default()
        };
        looks.push((from..text.len(), look));
    }
    StyledText::new(text).with_highlights(looks)
}

/// A piece of paper to show such text on.
pub fn sheet(size: f32) -> Div {
    let t = on_page();
    div()
        .bg(t.paper)
        .text_color(t.text)
        .font_family("Liberation Serif")
        .text_size(px(size))
        .line_height(px(size * 1.35))
        .rounded(px(6.0))
}

/// Entries of a list below each other. What is before a tab, such as a number, has a column of its own.
pub fn entries(all: &[Vec<Run>], size: f32) -> Div {
    let line = |e: &Vec<Run>| {
        let tab = e.iter().position(|r| r.text.contains('\t'));
        let Some(i) = tab else { return div().w_full().child(words(e)) };
        let (mut head, mut rest) = (e[..=i].to_vec(), e[i..].to_vec());
        let (before, after) = e[i].text.split_once('\t').unwrap_or_default();
        head[i].text = before.into();
        rest[0].text = after.into();
        let head = div().flex_none().min_w(px(size * 1.6)).child(words(&head));
        div().w_full().flex().gap(px(size * 0.5)).child(head).child(div().flex_1().min_w_0().child(words(&rest)))
    };
    div().flex().flex_col().gap(px(size * 0.4)).children(all.iter().map(line))
}
