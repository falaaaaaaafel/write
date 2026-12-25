//! All that can be said about notes: where they are, how they are numbered and what stands above them.
use crate::{
    amount::{Amount, Confirmed, Measure},
    combo::{Combo, Leaving},
    dialog::{Deed, Form},
    kit::{card, line},
    numbering::{LOOKS, hinted},
    reach::Reach,
    sheet::{NoteSheet, Sheet, preview},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*,
};
use write_doc::{NoteKind, NoteLine, NoteOptions, NotePlace, Restart, page::NUMBERINGS};
use write_session::{Scope, Session};

const FOOT_PLACES: [(&str, NotePlace); 2] =
    [("Bottom of the page", NotePlace::PageBottom), ("Below the text", NotePlace::BelowText)];
const END_PLACES: [(&str, NotePlace); 2] =
    [("End of the document", NotePlace::DocumentEnd), ("End of the section", NotePlace::SectionEnd)];
const COLUMNS: [(&str, Option<usize>); 5] =
    [("As the text", None), ("One", Some(1)), ("Two", Some(2)), ("Three", Some(3)), ("Four", Some(4))];
const RESTARTS: [(&str, Restart); 3] = [
    ("Continuous", Restart::Never),
    ("Restart in each section", Restart::EachSection),
    ("Restart on each page", Restart::EachPage),
];
const LINES: [(&str, NoteLine); 3] =
    [("Short", NoteLine::Short), ("Full width", NoteLine::Full), ("None", NoteLine::None)];
/// The signs that come one after the other, and what files call that.
const SIGNS: (&str, &str) = ("*, †, ‡, §, …", "chicago");
/// What a file has that the lists do not.
const OWN: &str = "As in the file";
/// The highest number that notes can begin with, as in Word.
const MOST: f32 = 16383.0;

/// The boxes for notes of one kind.
struct Side {
    kind: NoteKind,
    was: NoteOptions,
    line_was: NoteLine,
    /// Not all sections say the same about them.
    mixed: bool,
    place: Entity<Combo>,
    columns: Entity<Combo>,
    look: Entity<Combo>,
    start: Entity<Amount>,
    restart: Entity<Combo>,
    line: Entity<Combo>,
}

pub struct NoteForm {
    tab: usize,
    sides: [Side; 2],
    page: Sheet,
    reach: Reach,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for NoteForm {}

impl Focusable for NoteForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.sides[self.tab].place.focus_handle(cx)
    }
}

/// What a choice is called.
fn name_of<T: PartialEq>(all: &[(&'static str, T)], value: &T) -> &'static str {
    all.iter().find(|a| a.1 == *value).map_or(OWN, |a| a.0)
}

/// What the box says now, or what was there before.
fn chosen<T: Clone>(all: &[(&'static str, T)], c: &Entity<Combo>, was: &T, cx: &App) -> T {
    let name = c.read(cx).value(cx);
    all.iter().find(|a| a.0 == &*name).map_or(was, |a| &a.1).clone()
}

/// The formats that numbers can have, with their names in files.
fn looks() -> Vec<(&'static str, &'static str)> {
    LOOKS.into_iter().zip(NUMBERINGS).chain([SIGNS]).collect()
}

fn places(kind: NoteKind) -> &'static [(&'static str, NotePlace)] {
    if kind == NoteKind::Foot { &FOOT_PLACES } else { &END_PLACES }
}

/// Endnotes are not on the pages of what they are about.
fn restarts(kind: NoteKind) -> &'static [(&'static str, Restart)] {
    if kind == NoteKind::Foot { &RESTARTS } else { &RESTARTS[..2] }
}

impl Side {
    fn new(s: &Session, kind: NoteKind, w: &mut Window, cx: &mut Context<NoteForm>) -> Side {
        let (was, line_was) = (s.note_options(kind), s.snapshot().note_line(kind));
        let mut choice = |name, options: Vec<&'static str>, now: String| {
            cx.new(|cx| {
                let options = options.into_iter().map(SharedString::from).collect();
                let mut c = Combo::new(name, options, false, Leaving::Keeps, w, cx);
                c.put(now.into(), cx);
                c
            })
        };
        let names = |all: &[(&'static str, NotePlace)]| all.iter().map(|a| a.0).collect();
        let format = looks().iter().find(|l| l.1 == &*was.format).map_or(&*was.format, |l| l.0).to_string();
        let place = choice("Place", names(places(kind)), name_of(places(kind), &was.place).into());
        let columns = COLUMNS.map(|c| c.0).to_vec();
        let columns = choice("Columns", columns, name_of(&COLUMNS, &was.columns).into());
        let look = choice("Number format", looks().iter().map(|l| l.0).collect(), format);
        let ways = restarts(kind).iter().map(|r| r.0).collect();
        let restart = choice("Numbering", ways, name_of(&RESTARTS, &was.restart).into());
        let line = choice("Line above", LINES.map(|l| l.0).to_vec(), name_of(&LINES, &line_was).into());
        let first = Some(was.start as f32);
        let start = cx.new(|cx| Amount::new("Start at", Measure::Count, (1.0, MOST), first, w, cx));
        let notes = s.snapshot().notes();
        let mixed = (0..s.layout().sections.len()).any(|n| *notes.options(n, kind) != was);
        Side { kind, was, line_was, mixed, place, columns, look, start, restart, line }
    }

    fn combos(&self) -> [&Entity<Combo>; 5] {
        [&self.place, &self.columns, &self.look, &self.restart, &self.line]
    }

    /// The notes as the boxes have them now. A number that can not be read stays as it was.
    fn now(&self, cx: &App) -> NoteOptions {
        let look = self.look.read(cx).value(cx);
        let format = looks().iter().find(|l| l.0 == &*look).map_or(&*look, |l| l.1).into();
        NoteOptions {
            place: chosen(places(self.kind), &self.place, &self.was.place, cx),
            columns: chosen(&COLUMNS, &self.columns, &self.was.columns, cx),
            format,
            start: self.start.read(cx).value(cx).map_or(self.was.start, |n| n as i32),
            restart: chosen(&RESTARTS, &self.restart, &self.was.restart, cx),
        }
    }

    fn line(&self, cx: &App) -> NoteLine {
        chosen(&LINES, &self.line, &self.line_was, cx)
    }
}

impl NoteForm {
    pub fn new(s: &Session, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let sides = NoteKind::ALL.map(|kind| Side::new(s, kind, w, cx));
        // Notes that differ stay so, unless the whole document is asked for.
        let mixed = sides.iter().any(|side| side.mixed);
        let mut of = [Scope::Document, Scope::Sections, Scope::Onward];
        if mixed {
            of.swap(0, 1);
        }
        let reach = Reach::new(s, &of, w, cx);
        let mut watch = reach.watch(cx);
        for side in &sides {
            for c in side.combos() {
                watch.push(cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
                watch.push(cx.observe(c, |_, _, cx| cx.notify()));
            }
            watch.push(cx.subscribe(&side.start, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        NoteForm { tab: 0, sides, page: Sheet::of(s.section()), reach, _watch: watch }
    }

    /// A page with notes as they will be.
    fn sheet(&self, cx: &App) -> Sheet {
        let side = &self.sides[self.tab];
        let now = side.now(cx);
        let own = self.page.columns.len().max(1);
        let notes = NoteSheet {
            columns: now.columns.filter(|_| side.kind == NoteKind::Foot).unwrap_or(own),
            line: match side.line(cx) {
                NoteLine::None => 0.0,
                NoteLine::Full => 1.0,
                _ => 0.32,
            },
            low: now.place == NotePlace::PageBottom,
        };
        Sheet { notes: Some(notes), ..self.page.clone() }
    }
}

impl Render for NoteForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let side = &self.sides[self.tab];
        let foot = side.kind == NoteKind::Foot;
        let choice = |name: &'static str, c: &Entity<Combo>| -> AnyElement {
            line(name, div().w(px(212.0)).child(c.clone())).into_any_element()
        };
        let place = choice("Place", &side.place);
        let above = choice("Line above", &side.line);
        let numbers = vec![
            choice("Number format", &side.look),
            line("Start at", div().w(px(104.0)).child(side.start.clone())).into_any_element(),
            choice("Numbering", &side.restart),
        ];
        let (one, all) = match foot {
            true => (vec![place, choice("Columns", &side.columns)], vec![above]),
            false => (vec![], vec![place, above]),
        };
        let told = match foot {
            true => "The line above is the same in the whole document.",
            false => "The place and the line above are the same in the whole document.",
        };
        let column = || div().flex().flex_col().gap(px(14.0));
        let boxes = column()
            .flex_1()
            .min_w_0()
            .children((!one.is_empty()).then(|| card(None, one)))
            .child(card(None, numbers))
            .child(column().gap(px(8.0)).child(card(None, all)).child(hinted("file", theme().quiet, told.into())));
        let page = column().w(px(184.0)).flex_none().child(preview(&[self.sheet(cx)])).children(self.reach.view());
        div().flex().gap(px(16.0)).child(boxes).child(page)
    }
}

impl Form for Entity<NoteForm> {
    fn tabs(&self, _: &App) -> &'static [&'static str] {
        &["Footnotes", "Endnotes"]
    }
    fn turn_to(&self, tab: usize, cx: &mut App) {
        self.update(cx, |f, cx| {
            f.tab = tab;
            cx.notify();
        });
    }
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (640.0, Some(366.0))
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let scope = f.reach.scope(cx);
        let (mut options, mut lines) = (vec![], vec![]);
        for (tab, side) in f.sides.iter().enumerate() {
            side.start.read(cx).given(cx)?;
            let (now, line) = (side.now(cx), side.line(cx));
            // The same for more than was looked at is still a change, unless it is the line that was asked for.
            let evens = side.mixed && scope == Scope::Document && tab == f.tab && line == side.line_was;
            if now != side.was || evens {
                options.push((side.kind, now));
            }
            if line != side.line_was {
                lines.push((side.kind, line));
            }
        }
        let some = !options.is_empty() || !lines.is_empty();
        Ok(some.then(|| Deed::change(move |s| s.change_notes(scope, &options, &lines))))
    }
}
