//! Citations, and lines of lists and indexes, in the window with the looks that they have on the page.
use crate::{
    size::px,
    theme::{on_page, theme},
};
use gpui::{
    Div, FontStyle, FontWeight, HighlightStyle, Role, SharedString, Stateful, StyledText, UnderlineStyle, div,
    prelude::*,
};
use write_cite::{Looks, Run};
use write_doc::{index::IndexLine, model::Props, rich::Rich};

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
fn styled<'a>(parts: impl Iterator<Item = (&'a str, Looks)>) -> StyledText {
    let (mut text, mut looks) = (String::new(), Vec::new());
    for (part, l) in parts {
        let from = text.len();
        match (l.raised, l.small_caps) {
            (true, _) => text.extend(part.chars().map(raised)),
            (_, true) => text.push_str(&part.to_uppercase()),
            _ => text.push_str(part),
        }
        let look = HighlightStyle {
            font_style: l.italic.then_some(FontStyle::Italic),
            font_weight: l.bold.then_some(FontWeight::BOLD),
            underline: l.underline.then(|| UnderlineStyle { thickness: gpui::px(1.0), ..Default::default() }),
            ..HighlightStyle::default()
        };
        looks.push((from..text.len(), look));
    }
    StyledText::new(text).with_highlights(looks)
}

pub fn words(runs: &[Run]) -> StyledText {
    styled(runs.iter().map(|r| (r.text.as_str(), r.looks)))
}

fn rich(text: &Rich) -> StyledText {
    let looks = |p: &Props| {
        let val = |k: &str| p.el(k).map(|e| e.val().unwrap_or("on").to_string());
        let on = |k: &str| val(k).is_some_and(|v| !matches!(&*v, "0" | "false" | "off" | "none"));
        Looks {
            italic: on("i"),
            bold: on("b"),
            underline: on("u"),
            raised: val("vertAlign").is_some_and(|v| v == "superscript"),
            lowered: val("vertAlign").is_some_and(|v| v == "subscript"),
            small_caps: on("caps") || on("smallCaps"),
        }
    };
    styled(text.parts().iter().map(|(part, p)| (part.as_str(), looks(p))))
}

/// What fills the space before the pages of a list.
pub fn filling(leader: Option<char>) -> SharedString {
    let sign = match leader {
        Some('.') => ". ",
        Some('·') => "· ",
        Some('-') => "- ",
        Some(_) => "_",
        None => "",
    };
    sign.repeat(160).into()
}

/// The lines of an index or of a table of authorities below each other. What is behind a tab is at the right.
pub fn index_lines(lines: &[IndexLine], leader: Option<char>, size: f32) -> Div {
    let line = |l: &IndexLine| {
        let (mut head, mut pages) = (Rich::default(), None);
        for (c, look) in l.text.letters() {
            match (c, &mut pages) {
                ('\t', None) => pages = Some(Rich::default()),
                (c, Some(pages)) => pages.push(c, look),
                (c, None) => head.push(c, look),
            }
        }
        let row = div().w_full().flex().items_end();
        // A blank line stands above some entries.
        let row = row.min_h(px(size * 1.35)).when(l.level == 0, |d| d.font_weight(FontWeight::BOLD));
        let head = div().pl(px(size * 1.2 * l.level.saturating_sub(1) as f32)).min_w_0().child(rich(&head));
        match pages {
            None => row.child(head.flex_1()),
            Some(pages) => row
                .child(head)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(8.0))
                        .h(px(size * 1.35))
                        .overflow_hidden()
                        .pl(px(3.0))
                        .child(div().whitespace_nowrap().child(filling(leader))),
                )
                .child(div().flex_none().pl(px(3.0)).child(rich(&pages))),
        }
    };
    div().flex().flex_col().w_full().children(lines.iter().map(line))
}

/// The same for those who hear it.
pub fn told(lines: &[IndexLine]) -> String {
    let all: Vec<String> = lines.iter().map(|l| l.text.text().replace('\t', " ")).collect();
    all.iter().filter(|l| !l.trim().is_empty()).map(String::as_str).collect::<Vec<_>>().join("; ")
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

/// The place in a dialog for a list as it will come out. `paper` has these lines on it.
pub fn preview(name: &'static str, lines: &[IndexLine], paper: Div) -> Stateful<Div> {
    let words = div().id("lines").role(Role::Note).aria_label(told(lines)).size_full().child(paper);
    let frame = div().id(name).role(Role::Group).aria_label(name).debug_selector(|| name.to_string());
    frame.h(px(196.0)).flex_none().rounded(px(16.0)).bg(theme().fill).p(px(12.0)).child(words)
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
