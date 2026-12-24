//! Boxes for all that can be said about pages, and small pictures of pages.
use crate::{
    amount::{Amount, Confirmed, Measure},
    combo::{Combo, Leaving},
    dialog::{Deed, Form},
    kit::{card, icon, labelled, line, pair, segments, switch_line},
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, MouseButton,
    Pixels, Render, Role, SharedString, Subscription, Toggled, Window, canvas, div, fill, point, prelude::*, px, size,
};
use std::sync::Arc;
use write_doc::{
    PageChange,
    format::{Align, Edges},
    page::{NUMBERINGS, PAPER_RANGE, PAPERS},
};
use write_session::Session;

/// Which boxes show: those for the margins, the paper, or headers and the like.
const TABS: [&str; 3] = ["Margins", "Paper", "Layout"];

/// A page as a small picture.
#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    pub size: (f32, f32),
    pub margins: Edges<f32>,
    pub gutter: f32,
    /// A page number: at the bottom or the top, and on which side.
    pub number: Option<(bool, Align)>,
}

impl Sheet {
    /// Draws the page as large as there is room for.
    pub fn draw(self, b: Bounds<Pixels>, w: &mut Window) {
        let t = theme();
        let k = (f32::from(b.size.width) / self.size.0).min(f32::from(b.size.height) / self.size.1);
        let (wide, high) = (self.size.0 * k, self.size.1 * k);
        let corner = b.center() - point(px(wide / 2.0), px(high / 2.0));
        let at = |x: f32, y: f32| corner + point(px(x * k), px(y * k));
        let area = |x: f32, y: f32, w: f32, h: f32| Bounds::new(at(x, y), size(px(w * k), px(h * k)));
        let sheet = area(0.0, 0.0, self.size.0, self.size.1);
        w.paint_quad(fill(sheet, t.box_edge).corner_radii(px(3.0)));
        w.paint_quad(fill(sheet.inset(px(1.0)), t.surface).corner_radii(px(2.0)));
        let m = self.margins;
        if self.gutter > 0.0 {
            w.paint_quad(fill(area(1.0 / k, 1.0 / k, self.gutter, self.size.1 - 2.0 / k), t.chosen));
        }
        let left = m.left + self.gutter;
        let (inner, tall) = (self.size.0 - left - m.right, self.size.1 - m.top.abs() - m.bottom.abs());
        if inner <= 0.0 || tall <= 0.0 {
            return;
        }
        let body = area(left, m.top.abs(), inner, tall);
        w.paint_quad(fill(body, t.accent.opacity(0.07)));
        // Text as bars: a paragraph of four lines, and then another one.
        let (bar, pitch) = ((f32::from(b.size.height) / 60.0).clamp(1.2, 3.5), (high / 17.0).max(3.0));
        let mut y = pitch * 0.4;
        let mut i = 0;
        while y + bar <= f32::from(body.size.height) {
            let long = body.size.width * [0.98, 0.94, 1.0, 0.55][i % 4];
            let line = Bounds::new(body.origin + point(px(0.0), px(y)), size(long, px(bar)));
            w.paint_quad(fill(line, t.accent.opacity(0.45)).corner_radii(px(bar / 2.0)));
            y += if i % 4 == 3 { pitch * 1.5 } else { pitch };
            i += 1;
        }
        if let Some((bottom, align)) = self.number {
            let long = body.size.width * 0.16;
            let x = match align {
                Align::Center => (body.size.width - long) / 2.0,
                Align::Right => body.size.width - long,
                _ => px(0.0),
            };
            let thick = px(bar * 2.2);
            let y = if bottom {
                (body.bottom() + sheet.bottom() - thick) / 2.0
            } else {
                (sheet.top() + body.top() - thick) / 2.0
            };
            let mark = Bounds::new(point(body.left() + x, y), size(long, thick));
            w.paint_quad(fill(mark, t.rose).corner_radii(px(2.0)));
        }
    }

    pub fn picture(self, wide: f32, high: f32) -> AnyElement {
        canvas(|_, _, _| (), move |b, (), w, _| self.draw(b, w)).w(px(wide)).h(px(high)).flex_none().into_any_element()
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

/// How numbers of pages can look, in the order of their names in files.
const LOOKS: [&str; 5] = ["1, 2, 3, …", "a, b, c, …", "A, B, C, …", "i, ii, iii, …", "I, II, III, …"];

pub struct PageForm {
    tab: usize,
    was: Was,
    margins: [Entity<Amount>; 4],
    gutter: Entity<Amount>,
    wide: bool,
    paper: Entity<Combo>,
    size: [Entity<Amount>; 2],
    from: [Entity<Amount>; 2],
    /// Another first page, other even pages, and left and right that change places.
    flags: [bool; 3],
    /// The sections that it is about. Without a choice, there is one.
    reach: Option<Entity<Combo>>,
    _watch: Vec<Subscription>,
}

/// What there was when the form was opened.
struct Was {
    size: (f32, f32),
    margins: Edges<f32>,
    gutter: f32,
    from: [f32; 2],
    flags: [bool; 3],
}

const WHOLE: &str = "Whole document";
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
            _ => self.from[0].focus_handle(cx),
        }
    }
}

impl PageForm {
    pub fn new(s: &Session, measure: Measure, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (section, formats) = (s.section(), &s.layout().formats);
        let was = Was {
            size: section.size,
            margins: section.margins,
            gutter: section.gutter,
            from: [section.header, section.footer],
            flags: [section.first_differs, formats.even_odd, formats.mirrored],
        };
        const FAR: (f32, f32) = (0.0, 1584.0);
        let mut amount = |name, range, value: f32| cx.new(|cx| Amount::new(name, measure, range, Some(value), w, cx));
        let m = was.margins;
        let margins = [
            // Above and below, a negative margin says that a header never moves the text.
            amount("Top margin", (-1584.0, 1584.0), m.top),
            amount("Bottom margin", (-1584.0, 1584.0), m.bottom),
            amount("Left margin", FAR, m.left),
            amount("Right margin", FAR, m.right),
        ];
        let gutter = amount("Gutter", FAR, was.gutter);
        let size = [amount("Width", PAPER_RANGE, was.size.0), amount("Height", PAPER_RANGE, was.size.1)];
        let from = [amount("Header from top", FAR, was.from[0]), amount("Footer from bottom", FAR, was.from[1])];
        let mut choice = |name, options: Vec<&'static str>, value: &'static str| {
            cx.new(|cx| {
                let options = options.into_iter().map(SharedString::from).collect();
                let mut c = Combo::new(name, options, false, Leaving::Keeps, w, cx);
                c.set(value.into(), w, cx);
                c
            })
        };
        let papers = PAPERS.iter().map(|p| p.0).chain([CUSTOM]).collect();
        let paper = choice("Paper size", papers, paper_name(was.size).unwrap_or(CUSTOM));
        let here = if s.sections_here().len() > 1 { "Selected sections" } else { "This section" };
        let several = s.layout().sections.len() > s.sections_here().len();
        let reach = several.then(|| choice("Apply to", vec![here, WHOLE], here));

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
        for c in [Some(&paper), reach.as_ref()].into_iter().flatten() {
            watch.push(cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        PageForm {
            tab: 0,
            wide: was.size.0 > was.size.1,
            flags: was.flags,
            was,
            margins,
            gutter,
            paper,
            size,
            from,
            reach,
            _watch: watch,
        }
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
    fn changes(&self, cx: &App) -> Result<(bool, Vec<PageChange>), SharedString> {
        let whole = self.reach.as_ref().is_some_and(|r| &*r.read(cx).value(cx) == WHOLE);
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
        Ok((whole, out))
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn flag(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let (name, meaning) = FLAGS[i];
        switch_line(name, meaning, Some(self.flags[i]))
            .on_click(cx.listener(move |f, _, _, cx| {
                f.flags[i] = !f.flags[i];
                cx.notify();
            }))
            .into_any_element()
    }

    fn ways(&self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let margins = Edges { top: 120.0, bottom: 120.0, left: 110.0, right: 110.0 };
        let way = |(name, wide): (&'static str, bool)| {
            let size = if wide { (842.0, 595.0) } else { (595.0, 842.0) };
            div()
                .id(name)
                .role(Role::RadioButton)
                .aria_label(name)
                .aria_toggled(if self.wide == wide { Toggled::True } else { Toggled::False })
                .debug_selector(|| name.to_string())
                .tab_index(0)
                .h(px(28.0))
                .px(px(12.0))
                .flex()
                .items_center()
                .gap(px(7.0))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .on_click(cx.listener(move |f, _, _, cx| f.turn(wide, cx)))
                .child(Sheet { size, margins, gutter: 0.0, number: None }.picture(18.0, 18.0))
                .child(name)
        };
        let parts = [("Portrait", false), ("Landscape", true)].map(way).into();
        segments("orientation", Some(usize::from(self.wide)), parts, w, cx).role(Role::RadioGroup)
    }

    /// The page as it will be, or two of them that face each other.
    fn preview(&self, cx: &App) -> AnyElement {
        let t = theme();
        let [top, bottom, left, right] = self.margins.each_ref().map(|a| Self::value(a, cx).unwrap_or(0.0));
        let margins = Edges { top, bottom, left, right };
        let gutter = Self::value(&self.gutter, cx).unwrap_or(0.0);
        let page = Sheet { size: self.now(cx), margins, gutter, number: None };
        let pages = if self.flags[2] {
            let facing = Edges { left: right, right: left + gutter, ..margins };
            vec![Sheet { margins: facing, gutter: 0.0, ..page }, page]
        } else {
            vec![page]
        };
        let wide = if pages.len() == 2 { 78.0 } else { 150.0 };
        div()
            .id("preview")
            .role(Role::Image)
            .aria_label("Preview of the page")
            .h(px(262.0))
            .flex_none()
            .rounded(px(16.0))
            .bg(t.fill)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(4.0))
            .children(pages.into_iter().map(|p| p.picture(wide, 216.0)))
            .into_any_element()
    }
}

impl Render for PageForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let column = || div().flex().flex_col().gap(px(14.0));
        let amount = |name, a: &Entity<Amount>| line(name, div().w(px(104.0)).flex_none().child(a.clone()));
        let [top, bottom, left, right] = &self.margins;
        let sides = if self.flags[2] { ["Inside", "Outside"] } else { ["Left", "Right"] };
        let cards = match self.tab {
            0 => vec![
                card(
                    None,
                    vec![
                        pair(amount("Top", top), amount("Bottom", bottom)).into_any_element(),
                        pair(amount(sides[0], left), amount(sides[1], right)).into_any_element(),
                        amount("Gutter, for the binding", &self.gutter).into_any_element(),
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
            _ => vec![
                card(
                    Some("Distance from the edge of the page"),
                    vec![
                        amount("Header from top", &self.from[0]).into_any_element(),
                        amount("Footer from bottom", &self.from[1]).into_any_element(),
                    ],
                ),
                card(Some("Headers and footers"), vec![self.flag(0, cx), self.flag(1, cx)]),
            ],
        };
        let reach = self.reach.clone().map(|r| labelled("Apply to", r).flex_none());
        div()
            .h_full()
            .flex()
            .gap(px(16.0))
            .child(column().flex_1().min_w_0().children(cards))
            .child(column().w(px(184.0)).flex_none().child(self.preview(cx)).children(reach))
    }
}

impl Form for Entity<PageForm> {
    fn tabs(&self) -> &'static [&'static str] {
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
        (640.0, Some(328.0))
    }
    fn deed(&self, cx: &App) -> Result<Deed, SharedString> {
        let (whole, changes) = self.read(cx).changes(cx)?;
        Ok(Box::new(move |s| if changes.is_empty() { Ok(()) } else { s.change_pages(whole, &changes) }))
    }
}

/// How the pages of a section are numbered.
pub struct NumberForm {
    look: Entity<Combo>,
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
        self.look.focus_handle(cx)
    }
}

impl NumberForm {
    pub fn new(s: &Session, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let section = s.section();
        let at = NUMBERINGS.iter().position(|n| *n == &*section.number_format);
        let mut choice = |name, options: Vec<SharedString>, value: SharedString| {
            cx.new(|cx| {
                let mut c = Combo::new(name, options, false, Leaving::Keeps, w, cx);
                c.set(value, w, cx);
                c
            })
        };
        let look = choice(
            "Number format",
            LOOKS.map(SharedString::from).to_vec(),
            at.map_or(section.number_format.to_string().into(), |i| LOOKS[i].into()),
        );
        let first = s.sections_here().start == 0;
        let goes_on = if first { "Start at 1" } else { GOES_ON };
        let start = section.number_start;
        let from = choice(
            "Page numbering",
            vec![goes_on.into(), STARTS.into()],
            if start.is_some() { STARTS } else { goes_on }.into(),
        );
        let start = cx.new(|cx| {
            Amount::new("First number", Measure::Count, (0.0, 32767.0), Some(start.unwrap_or(1) as f32), w, cx)
        });
        let watch = vec![
            cx.subscribe(&look, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.subscribe(&from, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.subscribe(&start, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.observe(&from, |_, _, cx| cx.notify()),
        ];
        NumberForm { look, from, start, first, _watch: watch }
    }
}

impl Render for NumberForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let starts = &*self.from.read(cx).value(cx) == STARTS;
        let hint = if self.first { "Pages count from the start of the document." } else { "This is for one section." };
        let choice = |name, c: &Entity<Combo>| line(name, div().w(px(210.0)).child(c.clone())).into_any_element();
        let mut lines = vec![choice("Number format", &self.look), choice("Page numbering", &self.from)];
        if starts {
            lines.push(line("First number", div().w(px(104.0)).child(self.start.clone())).into_any_element());
        }
        div().flex().flex_col().gap(px(8.0)).child(card(None, lines)).child(
            div()
                .px(px(14.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_color(theme().quiet)
                .child(icon("hash", 16.0, theme().rose))
                .child(hint),
        )
    }
}

impl Form for Entity<NumberForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (420.0, None)
    }
    fn deed(&self, cx: &App) -> Result<Deed, SharedString> {
        let f = self.read(cx);
        let look = f.look.read(cx).value(cx);
        // A format that this list does not have stays as it is.
        let format: Arc<str> = LOOKS.iter().position(|l| *l == &*look).map_or(&*look, |i| NUMBERINGS[i]).into();
        let starts = &*f.from.read(cx).value(cx) == STARTS;
        f.start.read(cx).changed(cx)?;
        let start = f.start.read(cx).value(cx).filter(|_| starts).map(|n| n as i32);
        Ok(Box::new(move |s| s.change_pages(false, &[PageChange::Numbers(format, start)])))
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
