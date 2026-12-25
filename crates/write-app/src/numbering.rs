//! The boxes for how something is numbered: the format of its numbers, and the number of the chapter before them.
use crate::{
    amount::Confirmed,
    combo::{Combo, Leaving},
    kit::{icon, line, switch_line},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Hsla, IntoElement, Role, SharedString,
    Subscription, Window, div, prelude::*,
};
use std::sync::Arc;
use write_doc::{
    Chapter,
    page::{CHAPTER_SIGNS, NUMBERINGS},
};
use write_session::Session;

/// How numbers look, in the order of [`NUMBERINGS`].
pub const LOOKS: [&str; 5] = ["1, 2, 3, …", "a, b, c, …", "A, B, C, …", "i, ii, iii, …", "I, II, III, …"];
/// What can stand after the number of a chapter, in the order of [`CHAPTER_SIGNS`].
const SIGNS: [&str; 5] = ["Hyphen (-)", "Period (.)", "Colon (:)", "Em dash (—)", "En dash (–)"];

pub struct Numbering {
    look: Entity<Combo>,
    /// The number of the chapter comes first: that of the headings of a level, and then a sign.
    with_chapter: bool,
    level: Entity<Combo>,
    sign: Entity<Combo>,
    /// The levels of headings that have numbers.
    numbered: [bool; 9],
}

fn heading_name(level: usize) -> SharedString {
    format!("Heading {}", level + 1).into()
}

impl Numbering {
    /// The boxes for a form, which is drawn anew whenever something is chosen in them.
    pub fn new<F: EventEmitter<Confirmed> + 'static>(
        s: &Session,
        w: &mut Window,
        cx: &mut Context<F>,
    ) -> (Numbering, Vec<Subscription>) {
        let mut choice = |name, options: Vec<SharedString>| {
            cx.new(|cx| {
                let mut c = Combo::new(name, options.clone(), false, Leaving::Keeps, w, cx);
                c.put(options[0].clone(), cx);
                c
            })
        };
        let look = choice("Number format", LOOKS.map(SharedString::from).to_vec());
        let level = choice("Chapter starts with", (0..9).map(heading_name).collect());
        let sign = choice("Separator", SIGNS.map(SharedString::from).to_vec());
        let mut watch = Vec::new();
        for c in [&look, &level, &sign] {
            watch.push(cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
            watch.push(cx.observe(c, |_, _, cx| cx.notify()));
        }
        let formats = &s.layout().formats;
        let numbered = std::array::from_fn(|n| formats.list_of_heading(n).is_some());
        (Numbering { look, with_chapter: false, level, sign, numbered }, watch)
    }

    /// Shows other numbers in the boxes.
    pub fn set<F: 'static>(&mut self, format: &str, chapter: Option<Chapter>, cx: &mut Context<F>) {
        let look = NUMBERINGS.iter().position(|n| *n == format).map_or(format, |i| LOOKS[i]).to_string();
        self.look.update(cx, |c, cx| c.put(look.into(), cx));
        self.with_chapter = chapter.is_some();
        let now = chapter.unwrap_or(Chapter { level: 0, sign: '-' });
        self.level.update(cx, |c, cx| c.put(heading_name(now.level), cx));
        let sign = CHAPTER_SIGNS.iter().position(|s| s.0 == now.sign).unwrap_or(0);
        self.sign.update(cx, |c, cx| c.put(SIGNS[sign].into(), cx));
    }

    /// The name of the format in files, and the chapter that comes first. A format that the list does not have
    /// stays as it is.
    pub fn value(&self, cx: &App) -> (Arc<str>, Option<Chapter>) {
        let look = self.look.read(cx).value(cx);
        let format = LOOKS.iter().position(|l| *l == &*look).map_or(&*look, |i| NUMBERINGS[i]).into();
        let sign = self.sign.read(cx).value(cx);
        let sign = SIGNS.iter().position(|s| *s == &*sign).map_or('-', |n| CHAPTER_SIGNS[n].0);
        (format, self.with_chapter.then(|| Chapter { level: self.level(cx), sign }))
    }

    /// The level of the headings that chapters start with.
    fn level(&self, cx: &App) -> usize {
        let name = self.level.read(cx).value(cx);
        (0..9).find(|n| heading_name(*n) == name).unwrap_or(0)
    }

    /// What is missing for the number of the chapter.
    pub fn hint(&self, cx: &App) -> Option<SharedString> {
        let level = self.level(cx);
        let name = heading_name(level);
        (self.with_chapter && !self.numbered[level])
            .then(|| format!("{name} has no number yet. Choose chapter numbers under Home, Multilevel List.").into())
    }

    /// The line for the format.
    pub fn format(&self) -> AnyElement {
        choice("Number format", &self.look)
    }

    /// The lines for the number of the chapter. `of` finds these boxes in the form.
    pub fn chapter<F: 'static>(
        &self,
        meaning: &'static str,
        of: fn(&mut F) -> &mut Numbering,
        cx: &mut Context<F>,
    ) -> Vec<AnyElement> {
        let include = switch_line("Include chapter number", meaning, Some(self.with_chapter));
        let include = include.on_click(cx.listener(move |f, _, _, cx| {
            let on = &mut of(f).with_chapter;
            *on = !*on;
            cx.notify();
        }));
        let mut lines = vec![include.into_any_element()];
        if self.with_chapter {
            lines.extend([choice("Chapter starts with", &self.level), choice("Separator", &self.sign)]);
        }
        lines
    }
}

impl Focusable for Numbering {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.look.focus_handle(cx)
    }
}

fn choice(name: &'static str, c: &Entity<Combo>) -> AnyElement {
    line(name, div().w(px(240.0)).child(c.clone())).into_any_element()
}

/// A line below the cards of a dialog that explains something.
pub fn hinted(image: &'static str, tone: Hsla, hint: SharedString) -> impl IntoElement {
    div()
        .id("hint")
        .role(Role::Status)
        .aria_label(hint.clone())
        .px(px(14.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_color(theme().quiet)
        .child(icon(image, 16.0, tone))
        .child(div().flex_1().min_w_0().child(hint))
}
