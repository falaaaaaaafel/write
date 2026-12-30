//! Boxes for all that can be said about pages.
use crate::{
    amount::{Amount, Confirmed, Measure},
    combo::{Combo, Leaving},
    dialog::{Deed, Form},
    kit::{card, line, one_of, pair, radio, segments, switch_line},
    numbering::{Numbering, hinted},
    reach::Reach,
    sheet::{Sheet, preview},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role,
    SharedString, Subscription, Window, div, prelude::*,
};
use write_doc::{
    Binding, PageChange, Start,
    format::{Edges, VAlign},
    page::{PAPER_RANGE, PAPERS},
};
use write_session::{Scope, Session};

/// Which boxes show.
const TABS: [&str; 4] = ["Margins", "Paper", "Headers", "Section"];

/// Where a section can begin.
const BEGINS: [(Start, &str); 5] = [
    (Start::NextPage, "New page"),
    (Start::Continuous, "Same page"),
    (Start::NextColumn, "New column"),
    (Start::EvenPage, "Even page"),
    (Start::OddPage, "Odd page"),
];
/// Where text stands on a page that it does not fill.
const STANDS: [(VAlign, &str); 3] = [(VAlign::Top, "Top"), (VAlign::Center, "Center"), (VAlign::Bottom, "Bottom")];

/// The side where the first column is.
const WAYS: [(&str, bool); 2] = [("Left to right", false), ("Right to left", true)];

/// What the left and the right margin are called. In a book they are the inner and the outer one, by where it is bound.
pub fn sides(book: bool, binding: Binding) -> [&'static str; 2] {
    match (book, binding) {
        (false, _) => ["Left", "Right"],
        (true, Binding::Right) => ["Outside", "Inside"],
        (true, _) => ["Inside", "Outside"],
    }
}

/// The name of the box for the margin on one of those sides.
fn margin_name(side: &str) -> &'static str {
    match side {
        "Left" => "Left margin",
        "Right" => "Right margin",
        "Inside" => "Inside margin",
        _ => "Outside margin",
    }
}

/// The name of a paper by its size, whichever way it lies.
pub fn paper_name((w, h): (f32, f32)) -> Option<&'static str> {
    let near = |a: f32, b: u32| (a - b as f32 / 20.0).abs() < 1.1;
    let is = |p: &&(&str, (u32, u32))| {
        let (_, (pw, ph)) = **p;
        (near(w, pw) && near(h, ph)) || (near(w, ph) && near(h, pw))
    };
    PAPERS.iter().find(is).map(|p| p.0)
}

pub struct PageForm {
    tab: usize,
    was: Was,
    margins: [Entity<Amount>; 4],
    gutter: Entity<Amount>,
    binding: Binding,
    /// The first column is on the right.
    from_right: bool,
    wide: bool,
    paper: Entity<Combo>,
    size: [Entity<Amount>; 2],
    from: [Entity<Amount>; 2],
    /// Another first page, other even pages, and left and right that change places.
    flags: [bool; 3],
    begins: Entity<Combo>,
    stands: Entity<Combo>,
    /// There is a section before these, so that it matters how they begin.
    later: bool,
    reach: Reach,
    _watch: Vec<Subscription>,
}

/// What there was when the form was opened.
struct Was {
    size: (f32, f32),
    margins: Edges<f32>,
    gutter: f32,
    binding: Binding,
    from_right: bool,
    from: [f32; 2],
    flags: [bool; 3],
    begins: &'static str,
    stands: &'static str,
}

const CUSTOM: &str = "Custom size";
const FLAGS: [(&str, &str); 3] = [
    ("Different first page", "The first page has a header and footer of its own, or none."),
    ("Different odd and even pages", "Left and right pages have headers of their own. This is for the whole document."),
    ("Mirror margins", "Inside and outside in place of left and right, for a bound book."),
];

impl EventEmitter<Confirmed> for PageForm {}

impl Focusable for PageForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.tab {
            0 => self.margins[0].focus_handle(cx),
            1 => self.paper.focus_handle(cx),
            2 => self.from[0].focus_handle(cx),
            _ if self.starts(cx) => self.begins.focus_handle(cx),
            _ => self.stands.focus_handle(cx),
        }
    }
}

impl PageForm {
    pub fn new(s: &Session, measure: Measure, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (section, formats) = (s.section(), &s.layout().formats);
        let was = Was {
            size: section.size,
            margins: section.margins_told(),
            gutter: section.gutter,
            binding: section.binding,
            from_right: section.bidi,
            from: [section.header, section.footer],
            flags: [section.first_differs, formats.even_odd, formats.mirrored],
            begins: BEGINS.iter().find(|b| b.0 == section.start).map_or("", |b| b.1),
            stands: STANDS.iter().find(|b| b.0 == section.valign).map_or("", |b| b.1),
        };
        const FAR: (f32, f32) = (0.0, 1584.0);
        let mut amount = |name, range, value: f32| cx.new(|cx| Amount::new(name, measure, range, Some(value), w, cx));
        let m = was.margins;
        let [left, right] = sides(was.flags[2], was.binding);
        let margins = [
            // Above and below, a negative margin says that a header never moves the text.
            amount("Top margin", (-1584.0, 1584.0), m.top),
            amount("Bottom margin", (-1584.0, 1584.0), m.bottom),
            amount(margin_name(left), FAR, m.left),
            amount(margin_name(right), FAR, m.right),
        ];
        let gutter = amount("Gutter", FAR, was.gutter);
        let size = [amount("Width", PAPER_RANGE, was.size.0), amount("Height", PAPER_RANGE, was.size.1)];
        let from = [amount("Header from top", FAR, was.from[0]), amount("Footer from bottom", FAR, was.from[1])];
        let mut choice = |name, options: Vec<SharedString>, value: SharedString| {
            cx.new(|cx| {
                let mut c = Combo::new(name, options, false, Leaving::Keeps, w, cx);
                c.set(value, w, cx);
                c
            })
        };
        let papers = PAPERS.iter().map(|p| p.0.into()).chain([CUSTOM.into()]).collect();
        let paper = choice("Paper size", papers, paper_name(was.size).unwrap_or(CUSTOM).into());
        let begins = choice("Section start", BEGINS.map(|b| b.1.into()).to_vec(), was.begins.into());
        let stands = choice("Vertical alignment", STANDS.map(|b| b.1.into()).to_vec(), was.stands.into());
        let reach = Reach::new(s, &[Scope::Sections, Scope::Selection, Scope::Onward, Scope::Document], w, cx);

        let mut watch = Vec::new();
        for a in margins.iter().chain(&size).chain(&from).chain([&gutter]) {
            watch.push(cx.subscribe(a, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        for a in margins.iter().chain([&gutter]) {
            watch.push(cx.observe(a, |_, _, cx| cx.notify()));
        }
        for a in &size {
            watch.push(cx.observe_in(a, w, |f, _, w, cx| f.size_given(w, cx)));
        }
        watch.push(cx.observe_in(&paper, w, |f, _, w, cx| f.paper_chosen(w, cx)));
        for c in [&paper, &begins, &stands] {
            watch.push(cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        watch.push(cx.observe(&stands, |_, _, cx| cx.notify()));
        watch.extend(reach.watch(cx));
        PageForm {
            tab: 0,
            wide: was.size.0 > was.size.1,
            flags: was.flags,
            binding: was.binding,
            from_right: was.from_right,
            was,
            margins,
            gutter,
            paper,
            size,
            from,
            begins,
            stands,
            later: s.sections_here().end > 1,
            reach,
            _watch: watch,
        }
    }

    /// Whether there will be something before what this is for.
    fn starts(&self, cx: &App) -> bool {
        self.later || self.reach.scope(cx) != Scope::Sections
    }

    fn value(a: &Entity<Amount>, cx: &App) -> Option<f32> {
        a.read(cx).value(cx)
    }

    fn now(&self, cx: &App) -> (f32, f32) {
        let [w, h] = &self.size;
        (Self::value(w, cx).unwrap_or(self.was.size.0), Self::value(h, cx).unwrap_or(self.was.size.1))
    }

    fn put(&self, a: &Entity<Amount>, value: f32, cx: &mut Context<Self>) {
        a.update(cx, |a, cx| a.offer(a.measure(), value, cx));
    }

    /// Fills in the size of the paper that was chosen.
    fn paper_chosen(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let name = self.paper.read(cx).value(cx);
        if let Some((_, (w, h))) = PAPERS.iter().find(|p| p.0 == &*name)
            && paper_name(self.now(cx)) != Some(&*name)
        {
            let (short, long) = (*w as f32 / 20.0, *h as f32 / 20.0);
            let (w, h) = if self.wide { (long, short) } else { (short, long) };
            let [a, b] = self.size.clone();
            self.put(&a, w, cx);
            self.put(&b, h, cx);
        }
        cx.notify();
    }

    /// Another size has another name, and may lie on its side.
    fn size_given(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let size = self.now(cx);
        self.wide = size.0 > size.1;
        let name = SharedString::from(paper_name(size).unwrap_or(CUSTOM));
        self.paper.update(cx, |c, cx| c.set(name, w, cx));
        cx.notify();
    }

    /// Turns the paper, and the margins with it.
    fn turn(&mut self, wide: bool, cx: &mut Context<Self>) {
        if self.wide == wide {
            return;
        }
        let (w, h) = self.now(cx);
        let [a, b] = self.size.clone();
        self.put(&a, h, cx);
        self.put(&b, w, cx);
        let boxes = self.margins.clone();
        let [top, bottom, left, right] = boxes.each_ref().map(|a| Self::value(a, cx).unwrap_or(72.0));
        let to = match wide {
            true => [left, right, bottom.abs(), top.abs()],
            false => [right, left, top.abs(), bottom.abs()],
        };
        for (a, v) in boxes.iter().zip(to) {
            self.put(a, v, cx);
        }
        self.wide = wide;
        cx.notify();
    }

    /// What the user changed, or all there is when it is for other sections too.
    fn changes(&self, cx: &App) -> Result<(Scope, Vec<PageChange>), SharedString> {
        let scope = self.reach.scope(cx);
        let whole = scope == Scope::Document;
        let mut out = Vec::new();
        let given = |a: &Entity<Amount>| a.read(cx).changed(cx);
        let [w, h] = [given(&self.size[0])?, given(&self.size[1])?];
        if whole || w.is_some() || h.is_some() {
            out.push(PageChange::Size(w.unwrap_or(self.was.size.0), h.unwrap_or(self.was.size.1)));
        }
        let m = &self.margins;
        let [top, bottom, left, right] = [given(&m[0])?, given(&m[1])?, given(&m[2])?, given(&m[3])?];
        if whole || [top, bottom, left, right].iter().any(Option::is_some) {
            let was = self.was.margins;
            out.push(PageChange::Margins(Edges {
                top: top.unwrap_or(was.top),
                bottom: bottom.unwrap_or(was.bottom),
                left: left.unwrap_or(was.left),
                right: right.unwrap_or(was.right),
            }));
        }
        let one = |a: &Entity<Amount>, was: f32, change: fn(f32) -> PageChange| {
            Ok::<_, SharedString>(given(a)?.or(whole.then_some(was)).map(change))
        };
        out.extend(one(&self.gutter, self.was.gutter, PageChange::Gutter)?);
        out.extend(one(&self.from[0], self.was.from[0], PageChange::HeaderFrom)?);
        out.extend(one(&self.from[1], self.was.from[1], PageChange::FooterFrom)?);
        let kinds = [PageChange::FirstDiffers, PageChange::EvenDiffers, PageChange::Mirrored];
        for (i, change) in kinds.into_iter().enumerate() {
            if self.flags[i] != self.was.flags[i] || (whole && i == 0) {
                out.push(change(self.flags[i]));
            }
        }
        let turned = self.from_right != self.was.from_right;
        out.extend(turned.then_some(PageChange::FromRight(self.from_right)));
        let [at_top, was_at_top] = [self.binding, self.was.binding].map(|b| b == Binding::Top);
        if at_top != was_at_top {
            out.push(PageChange::GutterAtTop(at_top));
        }
        if !at_top && (turned || self.binding != self.was.binding) {
            out.push(PageChange::GutterOnRight(self.binding == Binding::Right));
        }
        let begins = self.begins.read(cx).value(cx);
        if *begins != *self.was.begins && self.starts(cx) {
            out.extend(BEGINS.iter().find(|b| *b.1 == *begins).map(|b| PageChange::Start(b.0)));
        }
        let stands = self.stands.read(cx).value(cx);
        if *stands != *self.was.stands {
            out.extend(STANDS.iter().find(|b| *b.1 == *stands).map(|b| PageChange::Align(b.0)));
        }
        Ok((scope, out))
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn flag(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let (name, meaning) = FLAGS[i];
        switch_line(name, meaning, Some(self.flags[i]))
            .on_click(cx.listener(move |f, _, _, cx| {
                f.flags[i] = !f.flags[i];
                f.call_sides(cx);
            }))
            .into_any_element()
    }

    fn ways(&self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let margins = Edges { top: 120.0, bottom: 120.0, left: 110.0, right: 110.0 };
        let way = |(name, wide): (&'static str, bool)| {
            let size = if wide { (842.0, 595.0) } else { (595.0, 842.0) };
            radio(name, self.wide == wide)
                .h(px(28.0))
                .px(px(12.0))
                .gap(px(7.0))
                .on_click(cx.listener(move |f, _, _, cx| f.turn(wide, cx)))
                .child(Sheet::new(size, margins).picture(18.0, 18.0))
                .child(name)
        };
        let parts = [("Portrait", false), ("Landscape", true)].map(way).into();
        segments("orientation", Some(usize::from(self.wide)), parts, w, cx).role(Role::RadioGroup)
    }

    /// On which side the room for the binding is. A book is bound at one of its sides.
    fn sides(&self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        const SIDES: [(Binding, &str); 3] = [(Binding::Left, "Left"), (Binding::Top, "Top"), (Binding::Right, "Right")];
        let book = self.flags[2];
        let all: Vec<_> = SIDES.into_iter().filter(|s| !book || s.0 != Binding::Top).collect();
        let now = if book && self.binding == Binding::Top { Binding::Left } else { self.binding };
        let way = |&(side, name): &(Binding, &'static str)| {
            radio(name, now == side)
                .h(px(26.0))
                .px(px(10.0))
                .on_click(cx.listener(move |f, _, _, cx| {
                    f.binding = side;
                    f.call_sides(cx);
                }))
                .child(name)
        };
        let on = all.iter().position(|s| s.0 == now);
        segments("binding", on, all.iter().map(way).collect(), w, cx).role(Role::RadioGroup)
    }

    /// Lets the pages begin on another side. The binding goes there as well, unless it is at the top.
    fn begin(&mut self, from_right: bool, cx: &mut Context<Self>) {
        if self.from_right != from_right && self.binding != Binding::Top {
            self.binding = if from_right { Binding::Right } else { Binding::Left };
        }
        self.from_right = from_right;
        self.call_sides(cx);
    }

    /// Gives the boxes for the margins at the sides the names that they have on such pages.
    fn call_sides(&mut self, cx: &mut Context<Self>) {
        for (a, name) in self.margins[2..].iter().zip(sides(self.flags[2], self.binding)) {
            a.update(cx, |a, cx| a.call(margin_name(name), cx));
        }
        cx.notify();
    }

    /// The page as it will be, or two of them that face each other.
    fn preview(&self, cx: &App) -> AnyElement {
        let [top, bottom, left, right] = self.margins.each_ref().map(|a| Self::value(a, cx).unwrap_or(0.0));
        let margins = Edges { top, bottom, left, right };
        let gutter = Self::value(&self.gutter, cx).unwrap_or(0.0);
        let stands = self.stands.read(cx).value(cx);
        let spot = STANDS.iter().find(|s| *s.1 == *stands && s.0 != VAlign::Top).map(|s| s.0);
        let (binding, from_right) = (self.binding, self.from_right);
        let page = Sheet { gutter, binding, from_right, spot, ..Sheet::new(self.now(cx), margins) };
        // A book that is bound on the right opens there.
        let pages = match (self.flags[2], binding) {
            (false, _) => vec![page],
            (true, Binding::Right) => vec![page.clone(), page.mirrored()],
            (true, _) => {
                let page = Sheet { binding: Binding::Left, ..page };
                vec![page.clone().mirrored(), page]
            }
        };
        preview(&pages)
    }
}

impl Render for PageForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let column = || div().flex().flex_col().gap(px(14.0));
        let boxed = |a: &Entity<Amount>| div().w(px(104.0)).flex_none().child(a.clone());
        let amount = |name, a: &Entity<Amount>| line(name, boxed(a));
        let [top, bottom, left, right] = &self.margins;
        let sides = sides(self.flags[2], self.binding);
        let choice = |name, c: &Entity<Combo>| line(name, div().w(px(180.0)).child(c.clone())).into_any_element();
        let cards = match self.tab {
            0 => vec![
                card(
                    None,
                    vec![
                        pair(amount("Top", top), amount("Bottom", bottom)).into_any_element(),
                        pair(amount(sides[0], left), amount(sides[1], right)).into_any_element(),
                        amount("Gutter, for the binding", &self.gutter).into_any_element(),
                        line("Binding side", self.sides(w, cx)).into_any_element(),
                    ],
                ),
                card(None, vec![line("Orientation", self.ways(w, cx)).into_any_element()]),
                card(None, vec![self.flag(2, cx)]),
            ],
            1 => vec![card(
                None,
                vec![
                    line("Paper size", div().w(px(180.0)).child(self.paper.clone())).into_any_element(),
                    amount("Width", &self.size[0]).into_any_element(),
                    amount("Height", &self.size[1]).into_any_element(),
                ],
            )],
            2 => vec![
                card(
                    Some("Distance from the edge of the page"),
                    vec![
                        amount("Header from top", &self.from[0]).into_any_element(),
                        amount("Footer from bottom", &self.from[1]).into_any_element(),
                    ],
                ),
                card(Some("Headers and footers"), vec![self.flag(0, cx), self.flag(1, cx)]),
            ],
            _ => {
                let begins = self.starts(cx).then(|| choice("Section start", &self.begins));
                let on = Some(usize::from(self.from_right));
                let way = one_of("Direction", &WAYS, on, Self::begin, w, cx).into_any_element();
                let stands = choice("Vertical alignment", &self.stands);
                vec![card(None, begins.into_iter().chain([stands, way]).collect())]
            }
        };
        div()
            .h_full()
            .flex()
            .gap(px(16.0))
            .child(column().flex_1().min_w_0().children(cards))
            .child(column().w(px(184.0)).flex_none().child(self.preview(cx)).children(self.reach.view()))
    }
}

impl Form for Entity<PageForm> {
    fn tabs(&self, _: &App) -> &'static [&'static str] {
        &TABS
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
        (640.0, Some(372.0))
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let (scope, changes) = self.read(cx).changes(cx)?;
        Ok((!changes.is_empty()).then(|| Deed::change(move |s| s.change_pages(scope, &changes))))
    }
}

/// How the pages of a section are numbered.
pub struct NumberForm {
    numbers: Numbering,
    from: Entity<Combo>,
    start: Entity<Amount>,
    /// The first section has none before it to go on from.
    first: bool,
    _watch: Vec<Subscription>,
}

const GOES_ON: &str = "Continue from previous section";
const STARTS: &str = "Start at";

impl EventEmitter<Confirmed> for NumberForm {}

impl Focusable for NumberForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.numbers.focus_handle(cx)
    }
}

impl NumberForm {
    pub fn new(s: &Session, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let section = s.section();
        let (mut numbers, mut watch) = Numbering::new(s, w, cx);
        numbers.set(&section.number_format, section.chapter, cx);
        let first = s.sections_here().start == 0;
        let goes_on = if first { "Start at 1" } else { GOES_ON };
        let start = section.number_start;
        let from = cx.new(|cx| {
            let mut c = Combo::new("Page numbering", vec![goes_on.into(), STARTS.into()], false, Leaving::Keeps, w, cx);
            c.set(if start.is_some() { STARTS } else { goes_on }.into(), w, cx);
            c
        });
        let start = cx.new(|cx| {
            Amount::new("First number", Measure::Count, (0.0, 32767.0), Some(start.unwrap_or(1) as f32), w, cx)
        });
        watch.extend([
            cx.subscribe(&from, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.subscribe(&start, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.observe(&from, |_, _, cx| cx.notify()),
        ]);
        NumberForm { numbers, from, start, first, _watch: watch }
    }
}

impl Render for NumberForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let starts = &*self.from.read(cx).value(cx) == STARTS;
        let usual = if self.first { "Pages count from the start of the document." } else { "This is for one section." };
        let hint = self.numbers.hint(cx).unwrap_or(usual.into());
        let from = line("Page numbering", div().w(px(240.0)).child(self.from.clone()));
        let mut lines = vec![self.numbers.format(), from.into_any_element()];
        if starts {
            lines.push(line("First number", div().w(px(104.0)).child(self.start.clone())).into_any_element());
        }
        let chapter = self.numbers.chapter("As in 2-1, for the first page of chapter 2.", |f| &mut f.numbers, cx);
        let cards = div().flex().flex_col().gap(px(8.0)).child(card(None, lines)).child(card(None, chapter));
        cards.child(hinted("hash", theme().rose, hint))
    }
}

impl Form for Entity<NumberForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (460.0, None)
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let (format, chapter) = f.numbers.value(cx);
        let starts = &*f.from.read(cx).value(cx) == STARTS;
        f.start.read(cx).changed(cx)?;
        let start = f.start.read(cx).value(cx).filter(|_| starts).map(|n| n as i32);
        let changes = [PageChange::Numbers(format, start), PageChange::ChapterNumber(chapter)];
        Ok(Some(Deed::change(move |s| s.change_pages(Scope::Sections, &changes))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn papers_by_their_size() {
        assert_eq!(paper_name((595.3, 841.9)), Some("A4"));
        assert_eq!(paper_name((841.9, 595.3)), Some("A4"));
        assert_eq!(paper_name((612.0, 792.0)), Some("Letter"));
        assert_eq!(paper_name((500.0, 500.0)), None);
    }
}
