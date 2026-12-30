//! The lists that are about sections: what breaks the text, how many columns it has, which way the pages
//! lie, and what can be done with a section in the pane with the pages.
use crate::{
    act::Act,
    kit::place_of_focus,
    paint::stroke,
    popup::{Item, Menu, Pick, Question, Weight},
    sheet::Sheet,
    size::px,
    theme::{on_page, theme},
    window::Shell,
};
use gpui::{
    AnyElement, Bounds, Context, IntoElement, Pixels, SharedString, Window, canvas, div, fill, point, prelude::*, size,
};
use std::{ops::RangeInclusive, rc::Rc};
use write_doc::{Keep, PageChange, Start, format::LineStyle, page::Columns};
use write_layout::section::Section;
use write_session::{Motion, Scope, Session};

/// The space between columns when nothing else is said.
pub const COLUMNS_APART: f32 = 36.0;

/// What a part of the document is called where one can choose what a change is for.
pub fn part_name(of: Scope, s: &Session) -> &'static str {
    let here = s.sections_here().len();
    match of {
        Scope::Onward => "From here on",
        Scope::Selection if s.any_selected() => "Selected text",
        Scope::Selection => "This table",
        Scope::Sections if here > 1 => "Selected sections",
        Scope::Sections if s.layout().sections.len() > 1 => "This section",
        Scope::Sections | Scope::Document => "Whole document",
    }
}

/// A choice with a picture, its name and what it means.
pub fn choice(
    name: impl Into<SharedString>,
    more: Option<String>,
    act: Act,
    on: bool,
    wide: f32,
    picture: impl Fn() -> AnyElement + 'static,
) -> Item {
    let name = name.into();
    let title = name.clone();
    let face = move || {
        let told = more.clone().map(|m| {
            div().text_size(px(12.0)).line_height(px(16.0)).text_color(theme().quiet).whitespace_nowrap().child(m)
        });
        div()
            .flex()
            .items_center()
            .gap(px(14.0))
            .py(px(4.0))
            .child(div().w(px(wide)).flex_none().flex().justify_center().child(picture()))
            .child(div().flex().flex_col().child(title.clone()).children(told))
            .into_any_element()
    };
    Item::Row(Pick { name, face: Rc::new(face), act, more: None, on })
}

/// The same with a page as its picture.
pub fn page_choice(name: impl Into<SharedString>, more: Option<String>, act: Act, on: bool, sheet: Sheet) -> Item {
    choice(name, more, act, on, 48.0, move || sheet.picture(48.0, 48.0))
}

/// Paper that lies on its other side.
pub fn turned((w, h): (f32, f32)) -> (f32, f32) {
    (h, w)
}

// --- Breaks ------------------------------------------------------------------------------------------

/// What a small page with a break on it shows.
#[derive(Clone, Copy)]
enum Mark {
    /// Three lines of text: where they begin, how long they are, and whether they belong to a new section.
    Text(f32, f32, f32, bool),
    /// The break itself.
    Cut(f32),
}

const PAGE: (f32, f32) = (32.0, 42.0);

fn draw_page(marks: &[Mark], b: Bounds<Pixels>, w: &mut Window) {
    let t = on_page();
    w.paint_quad(fill(b, t.box_edge).corner_radii(px(3.0)));
    w.paint_quad(fill(b.inset(px(1.0)), t.paper).corner_radii(px(2.0)));
    let at = |x: f32, y: f32| b.origin + point(px(x), px(y));
    for m in marks {
        match *m {
            Mark::Text(x, y, long, new) => {
                let ink = t.section(usize::from(new)).strong;
                for (n, part) in [1.0, 1.0, 0.6].into_iter().enumerate() {
                    let line = Bounds::new(at(x, y + 4.0 * n as f32), size(px(long * part), px(2.0)));
                    w.paint_quad(fill(line, ink).corner_radii(px(1.0)));
                }
            }
            Mark::Cut(y) => stroke(at(3.0, y), at(PAGE.0 - 3.0, y), px(1.0), LineStyle::Dashed, t.rose, w),
        }
    }
}

/// A page and what comes after it, which may have a number.
fn pages(first: &'static [Mark], next: Option<(&'static [Mark], &'static str)>) -> AnyElement {
    let page = |marks: &'static [Mark], number: &'static str| {
        let draw = canvas(|_, _, _| (), move |b, (), w, _| draw_page(marks, b, w)).absolute().inset_0();
        let number = div()
            .absolute()
            .bottom(px(2.0))
            .w_full()
            .text_center()
            .text_size(px(9.0))
            .line_height(px(11.0))
            .text_color(on_page().text)
            .child(number);
        div().relative().flex_none().w(px(PAGE.0)).h(px(PAGE.1)).child(draw).child(number)
    };
    let next = next.map(|(marks, number)| page(marks, number));
    div().flex().gap(px(5.0)).child(page(first, "")).children(next).into_any_element()
}

/// The list of all that breaks the text where the caret is.
pub fn break_items(s: &Session) -> Vec<Item> {
    use Mark::{Cut, Text};
    const FULL: &[Mark] = &[Text(5.0, 6.0, 22.0, false), Cut(20.0)];
    const SAME: &[Mark] = &[Text(5.0, 6.0, 22.0, false)];
    const NEW: &[Mark] = &[Text(5.0, 6.0, 22.0, true)];
    const BESIDE: &[Mark] = &[Text(4.0, 6.0, 10.0, false), Text(18.0, 6.0, 10.0, false)];
    const BELOW: &[Mark] =
        &[Text(5.0, 6.0, 22.0, false), Cut(20.0), Text(4.0, 25.0, 10.0, true), Text(18.0, 25.0, 10.0, true)];
    let one = |name, more: &str, act, picture: fn() -> AnyElement| {
        choice(name, Some(more.into()), act, false, 2.0 * PAGE.0 + 5.0, picture)
    };
    let mut out = Vec::new();
    if s.can_begin_page() {
        out.push(Item::Head("In the Same Section"));
        out.push(one("Page Break", "Goes on on the next page", Act::PageBreak, || pages(FULL, Some((SAME, "")))));
    }
    if s.can_break() {
        out.push(one("Column Break", "Goes on in the next column", Act::ColumnBreak, || pages(BESIDE, None)));
    }
    if s.can_begin_section() {
        out.push(Item::Head("A New Section, for Other Pages or Columns"));
        let begin = Act::SectionBreak;
        out.push(one("Next Page", "Begins on the next page", begin(Start::NextPage), || pages(FULL, Some((NEW, "")))));
        out.push(one("Continuous", "Begins on the same page", begin(Start::Continuous), || pages(BELOW, None)));
        out.push(one("Even Page", "Begins on the next even page", begin(Start::EvenPage), || {
            pages(FULL, Some((NEW, "2")))
        }));
        out.push(one("Odd Page", "Begins on the next odd page", begin(Start::OddPage), || {
            pages(FULL, Some((NEW, "3")))
        }));
    }
    out
}

// --- Columns -----------------------------------------------------------------------------------------

/// How the columns of a page are most often.
pub const LOOKS: [&str; 5] = ["One", "Two", "Three", "Left", "Right"];

/// The columns of one of these looks in so much room, with so much space between them. A narrow column next to the text is
/// as wide as one of three.
pub fn columns_like(look: usize, room: f32, space: f32, from_right: bool) -> Columns {
    let narrow = (room - 2.0 * space) / 3.0;
    let wide = 2.0 * narrow + space;
    match (look, from_right) {
        (3, false) | (4, true) => Columns::each(&[(narrow, space), (wide, 0.0)]).made_for(room),
        (3 | 4, _) => Columns::each(&[(wide, space), (narrow, 0.0)]).made_for(room),
        (n, _) => Columns::even(n + 1, space),
    }
}

/// Whether columns are as wide as others.
pub fn same_columns(a: &[(f32, f32)], b: &[(f32, f32)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() < 1.0)
}

/// The space that there is between columns now, for others in their place.
pub fn space_now(s: &Section) -> f32 {
    s.columns.first().filter(|_| s.columns.len() > 1).map_or(COLUMNS_APART, |c| c.1)
}

pub fn column_items(s: &Session) -> Vec<Item> {
    let now = s.section();
    let (room, space) = (now.body().w, space_now(now));
    // The selected text can have columns while the rest of the section has none.
    let part = s.any_selected() && s.scopes().contains(&Scope::Selection);
    let scope = if part { Scope::Selection } else { Scope::Sections };
    let look = |(n, name): (usize, &'static str)| {
        let columns = Columns { rule: now.rule && n > 0, ..columns_like(n, room, space, now.bidi) };
        let all = columns.widths.over(room);
        let on = same_columns(&now.columns, &all);
        let sheet = Sheet { columns: all, rule: columns.rule, ..Sheet::of(now) };
        let more = match n {
            3 => Some("A narrow column on the left".into()),
            4 => Some("A narrow column on the right".into()),
            _ => None,
        };
        page_choice(name, more, Act::Pages(scope, vec![PageChange::Columns(columns)]), on, sheet)
    };
    let head = Item::Head(if part { "For the Selected Text" } else { "For This Section" });
    let more = Item::act("sliders-horizontal", theme().blue, "More Columns…", Act::MoreColumns, true);
    let looks = LOOKS.into_iter().enumerate().map(look);
    std::iter::once(head)
        .filter(|_| part || s.layout().sections.len() > 1)
        .chain(looks)
        .chain([Item::Line, more])
        .collect()
}

// --- Orientation -------------------------------------------------------------------------------------

pub fn orientation_items(s: &Session) -> Vec<Item> {
    let now = s.section();
    let wide = now.size.0 > now.size.1;
    let sheet = |to: bool| {
        let plain = Sheet::plain();
        Sheet { size: if to { turned(plain.size) } else { plain.size }, ..plain }
    };
    let turn = |scope, to| Act::Pages(scope, vec![PageChange::Landscape(to)]);
    let way = |name, to: bool| page_choice(name, None, turn(Scope::Sections, to), wide == to, sheet(to));
    let mut out = vec![way("Portrait", false), way("Landscape", true)];
    // The way to one wide table in a long text, which is hard to find when there are only breaks.
    let mut rest = Vec::new();
    for scope in s.scopes() {
        let name = match (scope, s.any_selected()) {
            (Scope::Selection, true) => "Only the Selected Text",
            (Scope::Selection, false) => "Only This Table",
            (Scope::Onward, _) => "From Here On",
            _ => continue,
        };
        let more = format!("Gets {} pages of its own", if wide { "portrait" } else { "landscape" });
        rest.push(page_choice(name, Some(more), turn(scope, !wide), false, sheet(!wide)));
    }
    if !rest.is_empty() {
        out.push(Item::Head(if wide { "Turn to Portrait" } else { "Turn to Landscape" }));
        out.extend(rest);
    }
    out
}

// --- The pane with the pages -------------------------------------------------------------------------

/// What can be done with these sections, which share a card in the pane.
pub fn section_items(which: RangeInclusive<usize>, s: &Session) -> Vec<Item> {
    let t = theme();
    let of = &s.layout().sections;
    let mut out = vec![
        Item::act("sliders-horizontal", t.blue, "Page Setup…", Act::PageSetup(0), true),
        Item::act("columns", t.blue, "Columns…", Act::MoreColumns, true),
        Item::act("rectangle", t.blue, "Page Borders…", Act::PageBorders, true),
    ];
    let last = of.len() - 1;
    let joins = which.start().saturating_sub(1)..(which.end() + 1).min(last);
    if !joins.is_empty() {
        out.push(Item::Line);
    }
    out.extend(joins.map(|n| {
        let name = format!("Join Sections {} and {}", n + 1, n + 2);
        Item::act("arrows-merge", t.violet, name, Act::JoinSections(n), true)
    }));
    out
}

/// Says in what the pages of two sections differ.
fn unlike(a: &Section, b: &Section) -> String {
    let inside = |s: &Section| (s.edges(), s.gutter, s.header, s.footer);
    let all = [
        ("paper", a.size != b.size),
        ("margins", inside(a) != inside(b)),
        ("columns", (&a.columns, a.rule) != (&b.columns, b.rule)),
        ("directions", a.bidi != b.bidi),
        ("headers", a.headers != b.headers),
        ("footers", a.footers != b.footers),
        ("page numbers", (&a.number_format, a.chapter) != (&b.number_format, b.chapter)),
        ("page borders", a.borders != b.borders),
        ("vertical alignment", a.valign != b.valign),
    ];
    let names: Vec<_> = all.into_iter().filter(|p| p.1).map(|p| p.0).collect();
    match names.split_last() {
        None => "They have different settings.".into(),
        Some((one, [])) => format!("They have different {one}."),
        Some((last, rest)) => format!("They have different {} and {last}.", rest.join(", ")),
    }
}

impl Shell {
    /// Opens the list for sections that share a card in the pane with the pages. The caret goes to them, as
    /// the list is about where it is.
    pub(crate) fn section_menu(&mut self, which: RangeInclusive<usize>, w: &mut Window, cx: &mut Context<Self>) {
        let Some((desk, _)) = self.desk.clone() else { return };
        let there = |s: &mut Session| s.sections_here().len() == 1 && which.contains(&s.sections_here().start);
        if !self.session(cx, there).unwrap_or(false) {
            desk.update(cx, |d, cx| d.go_to_section(*which.start(), cx));
        }
        let Some(items) = self.session(cx, |s| section_items(which, s)) else { return };
        let button = w.last_input_was_keyboard().then(|| place_of_focus(w, cx)).flatten();
        let at = button.map_or(w.mouse_position(), |b| point(b.left(), b.bottom() + px(6.0)));
        self.menu = Some(Menu::new(at, None, items, w, cx));
    }

    /// Asks whose pages the text of two sections gets when they become one, if that makes a difference.
    pub(crate) fn keeps_which(&mut self, first: usize, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let sheets = self.session(cx, |s| {
            let of = &s.layout().sections;
            s.sections_differ(first).then(|| {
                let (a, b) = (&of[first], &of[first + 1]);
                (Sheet::of(a), Sheet::of(b), unlike(a, b))
            })
        });
        let Some((a, b, unlike)) = sheets.flatten() else { return false };
        let (one, two) = (first + 1, first + 2);
        let choices = vec![
            (format!("Like Section {one}"), a, Act::JoinKeeping(first, Keep::First)),
            (format!("Like Section {two}"), b, Act::JoinKeeping(first, Keep::Second)),
        ];
        let title = format!("Join Sections {one} and {two}?");
        let text = format!("{unlike} How should the pages of both look from now on?");
        self.question = Some(Question::pages(title, text, choices, w, cx));
        true
    }

    /// Asks before a header is one with that of the section before, when it has text of its own.
    pub(crate) fn drops_margin(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(m) = self.session(cx, |s| s.margin().filter(|_| s.margin_would_go())).flatten() else { return false };
        let (what, one, two) = (if m.footer { "Footer" } else { "Header" }, m.section, m.section + 1);
        let title = format!("Link to the {what} of Section {one}?");
        let text = format!("The {} of section {two} has other text, which is deleted then.", what.to_lowercase());
        let answers = vec![("Link", Act::DropMargin, Weight::Main), ("Cancel", Act::Escape, Weight::Other)];
        self.question = Some(Question::new(title, text, answers, w, cx));
        true
    }

    /// The same when the end of a section is what a key would take away.
    pub(crate) fn erases_break(&mut self, motion: Motion, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let first = self.session(cx, |s| s.break_beside(motion)).flatten();
        first.is_some_and(|n| self.keeps_which(n, w, cx))
    }

    /// The same when it is cut out.
    pub(crate) fn cuts_break(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let some = self.session(cx, |s| s.any_selected()).unwrap_or(false);
        let asks = some && self.erases_break(Motion::Left, w, cx);
        if let (true, Some((desk, _))) = (asks, self.desk.clone()) {
            desk.update(cx, |d, cx| d.run(&Act::Copy, cx));
        }
        asks
    }
}
