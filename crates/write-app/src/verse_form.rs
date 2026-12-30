//! Asks which verses of the Qur'an to put into the text, and how they are to stand there.
use crate::{
    amount::{Amount, Confirmed, Measure},
    choices::{choose, settings},
    combo::{Combo, Leaving},
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    home::{read_size, size_name, typeface},
    kit::{button, card, line, pair, radio, search_box, segments, switch_line},
    preview::{fitted, paper},
    rows::{Chose, Row, Rows},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton, Render,
    Role, SharedString, Subscription, Window, div, prelude::*,
};
use std::rc::Rc;
use write_doc::SIZES;
use write_quran::{Passage, SOURCE, find, surah, surahs, verse};
use write_session::{Quote, Quoting, Reference, Sample};

/// The font for lines of the list, clear also where it is small.
const SMALL: &str = "Noto Naskh Arabic";
/// So many letters of a verse are in the list.
const BEGIN: usize = 48;
/// The lines of the preview are about as wide as those of a page, in points. It is so high in the window.
const WIDE: f32 = 476.0;
const HIGH: f32 = 164.0;

const REFERENCES: [(&str, Reference); 3] =
    [("None", Reference::None), ("Latin", Reference::Latin), ("Arabic", Reference::Arabic)];

pub struct VerseForm {
    desk: Entity<Desk>,
    find: Entity<Field>,
    rows: Entity<Rows>,
    /// What the lines of the list stand for.
    found: Vec<Passage>,
    /// The surah that the boxes are about, and what was in them when it made sense the last time.
    now: Option<Passage>,
    ends: [Entity<Amount>; 2],
    how: Quoting,
    khat: Entity<Combo>,
    size: Entity<Combo>,
    sample: Option<Rc<Sample>>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for VerseForm {}

impl Focusable for VerseForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.find.focus_handle(cx)
    }
}

/// As much of a text as fits on a line of the list.
fn begin(text: &str) -> String {
    let Some((end, _)) = text.char_indices().nth(BEGIN) else { return text.into() };
    let whole = text[..end].rfind(' ').unwrap_or(end);
    format!("{}…", &text[..whole])
}

impl VerseForm {
    pub fn new(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let how = settings(cx).quoting;
        let find = cx.new(|cx| Field::new("Find a verse", "2:255, Yasin or an Arabic word", w, cx));
        let rows = cx.new(|cx| Rows::new("Verses", cx));
        let ends = ["From verse", "To verse"]
            .map(|name| cx.new(|cx| Amount::new(name, Measure::Count, (1.0, 1.0), Some(1.0), w, cx)));
        let session = desk.read(cx).session().clone();
        let khats: Vec<SharedString> = session.borrow().khats().into_iter().map(Into::into).collect();
        let khat = cx.new(|cx| {
            let mut c = Combo::new("Font", vec![], false, Leaving::Keeps, w, cx);
            c.offer(khats.into(), Some(Rc::new(move |name: &str| typeface(&session.borrow(), name))));
            c.put(how.khat.to_string().into(), cx);
            c
        });
        let size = cx.new(|cx| {
            let sizes = SIZES.iter().map(|s| size_name(*s).into()).collect();
            let mut c = Combo::new("Font Size", sizes, true, Leaving::Keeps, w, cx);
            c.put(size_name(how.size).into(), cx);
            c
        });
        let mut watch = vec![
            cx.subscribe(&find, |f, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                Typed::Step(down) => f.rows.update(cx, |r, cx| r.step(if *down { 1 } else { -1 }, cx)),
                Typed::Changed(_) => f.sift(cx),
                Typed::Left => cx.notify(),
            }),
            cx.subscribe(&rows, |f, rows, _: &Chose, cx| {
                let p = rows.read(cx).chosen().and_then(|i| f.found.get(i).copied());
                f.take(p, cx);
            }),
            cx.subscribe(&rows, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
        ];
        for c in [&khat, &size] {
            watch.push(cx.observe(c, |f, _, cx| f.heed(cx)));
            watch.push(cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        for a in &ends {
            watch.push(cx.observe(a, |f, _, cx| f.reach(cx)));
            watch.push(cx.subscribe(a, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        let mut form = VerseForm {
            desk,
            find,
            rows,
            found: vec![],
            now: None,
            ends,
            how,
            khat,
            size,
            sample: None,
            _watch: watch,
        };
        form.sift(cx);
        form
    }

    /// Lists what answers to what was typed, or else all surahs, and chooses the first of them.
    fn sift(&mut self, cx: &mut Context<Self>) {
        let asked = self.find.read(cx).text().trim().to_string();
        let small = typeface(&self.desk.read(cx).session().borrow(), SMALL);
        let row = |text: String, more: String| Row {
            text: text.into(),
            more: more.into(),
            more_in: small.clone(),
            ..Row::default()
        };
        let (found, rows): (_, Vec<_>) = match asked.is_empty() {
            true => {
                let each = |s: &write_quran::Surah| {
                    let p = Passage { surah: s.number, from: 1, to: 1 };
                    (p, row(format!("{}. {}", s.number, s.name), s.arabic.into()))
                };
                surahs().iter().map(each).unzip()
            }
            false => {
                let each = |p: Passage| {
                    let name = surah(p.surah).map_or("", |s| s.name);
                    let to = if p.to > p.from { format!("–{}", p.to) } else { String::new() };
                    let begins = verse(p.surah, p.from).map_or(String::new(), begin);
                    (p, row(format!("{name} {}:{}{to}", p.surah, p.from), begins))
                };
                find(&asked).into_iter().map(each).unzip()
            }
        };
        self.found = found;
        let on = (!rows.is_empty()).then_some(0);
        self.rows.update(cx, |r, cx| r.fill(rows, on, format!("No surah and no verse found for “{asked}”."), cx));
        self.take(self.found.first().copied(), cx);
    }

    /// Turns to these verses.
    fn take(&mut self, p: Option<Passage>, cx: &mut Context<Self>) {
        self.now = p;
        if let Some(p) = p {
            let last = f32::from(surah(p.surah).map_or(1, |s| s.verses));
            for (a, n, least) in [(&self.ends[0], p.from, 1.0), (&self.ends[1], p.to, f32::from(p.from))] {
                a.update(cx, |a, cx| {
                    a.limit((least, last));
                    a.set(Measure::Count, Some(f32::from(n)), cx);
                });
            }
        }
        self.look(cx);
    }

    fn whole(&mut self, cx: &mut Context<Self>) {
        let all = self.now.and_then(|p| Passage::new(p.surah, 1, surah(p.surah)?.verses));
        self.take(all, cx);
    }

    /// Takes the verses that are in the boxes, if they make sense.
    fn reach(&mut self, cx: &mut Context<Self>) {
        let Some(was) = self.now else { return };
        let last = f32::from(surah(was.surah).map_or(1, |s| s.verses));
        let [from, to] = self.ends.clone();
        if let Some(n) = from.read(cx).value(cx).map(|n| n as u16).filter(|n| *n != was.from) {
            // One verse stays one verse.
            let to_now = if was.to == was.from { n } else { was.to.max(n) };
            self.now = Some(Passage { from: n, to: to_now, ..was });
            to.update(cx, |a, cx| {
                a.limit((f32::from(n), last));
                a.set(Measure::Count, Some(f32::from(to_now)), cx);
            });
            return self.look(cx);
        }
        if let Some(n) = to.read(cx).value(cx).map(|n| n as u16).filter(|n| *n != was.to) {
            self.now = Some(Passage { to: n, ..was });
            self.look(cx);
        }
    }

    /// Takes the font and its size.
    fn heed(&mut self, cx: &mut Context<Self>) {
        let khat = self.khat.read(cx).value(cx);
        let size = read_size(&self.size.read(cx).value(cx)).unwrap_or(self.how.size);
        if *self.how.khat != *khat || self.how.size != size {
            (self.how.khat, self.how.size) = (khat.to_string().into(), size);
            self.look(cx);
        }
    }

    fn turn(&mut self, change: impl FnOnce(&mut Quoting), cx: &mut Context<Self>) {
        change(&mut self.how);
        self.look(cx);
    }

    /// Looks at how it will come out.
    fn look(&mut self, cx: &mut Context<Self>) {
        let session = self.desk.read(cx).session().clone();
        self.sample = self.now.map(|p| {
            let quote = Quote { passage: p, how: self.how.clone() };
            Rc::new(fitted(WIDE, HIGH, |wide| session.borrow_mut().quote_sample(&quote, wide)))
        });
        cx.notify();
    }

    /// The verses in the boxes, or what is wrong with them.
    fn chosen(&self, cx: &App) -> Result<Passage, SharedString> {
        let p = self.now.ok_or("Choose a verse first.")?;
        let [from, to] = [0, 1].map(|i| self.ends[i].read(cx).given(cx));
        Ok(Passage { from: from? as u16, to: to? as u16, ..p })
    }

    // --- Drawing --------------------------------------------------------------------------------

    /// A line on which one of a few things is chosen.
    fn one_of<T: Copy + 'static>(
        name: &'static str,
        all: &'static [(&'static str, T)],
        on: Option<usize>,
        take: fn(&mut Quoting, T),
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let choices = all.iter().enumerate().map(|(i, (name, what))| {
            let what = *what;
            radio(name, on == Some(i))
                .h(px(26.0))
                .px(px(11.0))
                .on_click(cx.listener(move |f, _, _, cx| f.turn(|q| take(q, what), cx)))
                .child(*name)
        });
        let choices = segments(name, on, choices.collect(), w, cx).role(Role::RadioGroup);
        line(name, choices.aria_label(name)).into_any_element()
    }

    /// Which verses, once it is known of which surah.
    fn verses(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let s = surah(self.now?.surah)?;
        let short = |name: &'static str, a: &Entity<Amount>| line(name, div().w(px(74.0)).child(a.clone()));
        let ends = pair(short("From", &self.ends[0]), short("To", &self.ends[1])).into_any_element();
        let whole = button("Whole Surah", false).h(px(30.0)).on_click(cx.listener(|f, _, _, cx| f.whole(cx)));
        let count: SharedString = format!("{}, {} verses", s.name, s.verses).into();
        Some(card(None, vec![line(count, whole).into_any_element(), ends]).into_any_element())
    }

    /// Who made the text, which has to stand near it.
    fn source() -> AnyElement {
        let t = theme();
        let says = format!("Text: {}, {}", SOURCE.0, SOURCE.1.trim_start_matches("https://"));
        div()
            .id("source")
            .role(Role::Link)
            .aria_label(says.clone())
            .debug_selector(|| "source".into())
            .tab_index(0)
            .px(px(8.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(|s| s.border_color(t.accent))
            .hover(|s| s.text_color(t.accent))
            .text_size(px(12.0))
            .line_height(px(18.0))
            .text_color(t.quiet)
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .on_click(|_, _, cx| cx.open_url(SOURCE.1))
            .child(says)
            .into_any_element()
    }
}

impl Render for VerseForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let how = &self.how;
        let place: &[(&str, bool)] = &[("Own Paragraph", true), ("In the Sentence", false)];
        let place = Self::one_of("Place", place, Some(usize::from(!how.apart)), |q, on| q.apart = on, w, cx);
        let on = REFERENCES.iter().position(|r| r.1 == how.reference);
        let reference = Self::one_of("Reference", &REFERENCES, on, |q, to| q.reference = to, w, cx);
        let turned = |name, on, turn: fn(&mut Quoting)| {
            switch_line(name, "", Some(on))
                .on_click(cx.listener(move |f, _, _, cx| f.turn(turn, cx)))
                .into_any_element()
        };
        let mut lines = vec![
            line("Font", div().w(px(226.0)).child(self.khat.clone())).into_any_element(),
            line("Size", div().w(px(84.0)).child(self.size.clone())).into_any_element(),
            place,
            reference,
            turned("Verse brackets", how.brackets, |q| q.brackets = !q.brackets),
            turned("Verse numbers", how.numbers, |q| q.numbers = !q.numbers),
        ];
        if self.now.is_some_and(|p| p.from == 1 && write_quran::bismillah(p.surah).is_some()) {
            lines.push(turned("Bismillah above", how.bismillah, |q| q.bismillah = !q.bismillah));
        }
        let left = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(search_box(&self.find, w, cx))
            // As high as the other side is with its last line, so that nothing jumps when that comes and goes.
            .child(div().flex_1().min_h(px(164.0)).child(self.rows.clone()))
            .children(self.verses(cx));
        let right = div().w(px(348.0)).flex_none().child(card(None, lines));
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(paper("preview", self.sample.clone(), HIGH, &self.desk, cx))
            .child(div().flex().gap(px(12.0)).child(left).child(right))
            .child(div().flex().justify_center().child(Self::source()))
    }
}

impl Form for Entity<VerseForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (712.0, None)
    }
    fn verb(&self, _: &App) -> &'static str {
        "Insert"
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let quote = Quote { passage: f.chosen(cx)?, how: f.how.clone() };
        Ok(Some(Deed::change(move |s| s.insert_quote(&quote))))
    }
    fn keep(&self, cx: &mut App) {
        let how = self.read(cx).how.clone();
        choose(cx, |s| s.quoting = how);
    }
}
