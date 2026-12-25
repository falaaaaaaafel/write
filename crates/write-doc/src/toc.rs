//! Tables of contents and lists of figures: what belongs in them.
use crate::{
    Pos,
    caption::counts,
    code::Code,
    format::{Formats, StyleKind},
    model::{Obj, Para, Props, Run},
    numbering::Suffix,
    refs::Refs,
    rich::Rich,
};
use std::{
    collections::HashMap,
    ops::{Range, RangeInclusive},
    sync::Arc,
};

/// What a table is made of, as its field says. Levels count from 1.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Paragraphs in a style with one of these levels, such as headings.
    pub headings: Option<RangeInclusive<usize>>,
    /// Paragraphs in other styles, by their names, and the level of each.
    pub styles: Vec<(String, usize)>,
    /// Whether the names and levels of these are parted by `;` and not by `,`, as in some countries.
    pub semicolons: bool,
    /// Paragraphs that have a level by themselves.
    pub outline: bool,
    /// Captions of one kind, such as `Figure`.
    pub captions: Option<String>,
    /// Whether it is a list of figures or the like, which has a style of its own for the lines.
    pub of_figures: bool,
    /// Whether these come without the word and the number.
    pub bare: bool,
    /// Entries that stand in the text as fields of their own, by their kind and levels.
    pub entries: Option<(String, RangeInclusive<usize>)>,
    /// The levels that show no page.
    pub pageless: Option<RangeInclusive<usize>>,
    /// What stands before the page. `None` for a tab.
    pub between: Option<String>,
    /// The kind of numbers, such as those of chapters, that pages begin with, and what follows these.
    pub parts: Option<(String, String)>,
    /// The part of the text that it is about.
    pub part: Option<String>,
    pub links: bool,
    /// Whether pages are left out where there are none, as on the web.
    pub web: bool,
    pub keeps_tabs: bool,
    pub keeps_breaks: bool,
}

/// What tells letters of a paragraph apart from its others, such as the slant of a name.
pub(crate) fn apart(formats: &Formats, p: &Para) -> impl Fn(&Props) -> Props + use<> {
    let style = formats.run(&formats.style_of(&p.props), None, &Props::default());
    move |run| {
        let on = |k: &str| run.el(k).is_some_and(|e| !matches!(e.val(), Some("0" | "false" | "off")));
        let usual = [style.bold, style.bold_cs, style.italic, style.italic_cs];
        let slants = SLANTS.into_iter().zip(usual).filter(|(k, usual)| !usual && on(k)).map(|s| s.0);
        let all = SIGNS.into_iter().chain(slants);
        all.filter_map(|k| Some((k.to_string(), run.get(k)?.to_string()))).collect()
    }
}

/// Everything that [`apart`] can tell.
pub(crate) fn signs() -> impl Iterator<Item = &'static str> {
    SIGNS.into_iter().chain(SLANTS)
}

const SLANTS: [&str; 4] = ["b", "bCs", "i", "iCs"];
/// The marks of letters that go along to a table. What says how large they are or in what color does not.
const SIGNS: [&str; 14] = [
    "caps",
    "smallCaps",
    "strike",
    "dstrike",
    "outline",
    "shadow",
    "emboss",
    "imprint",
    "vertAlign",
    "spacing",
    "kern",
    "position",
    "rtl",
    "snapToGrid",
];

/// Stands for a hyphen at which no line ends.
pub(crate) const HYPHEN: char = '\u{2011}';

/// Those that a line can have.
const LEVELS: RangeInclusive<usize> = 1..=9;

/// A range of levels such as `1-3`, or all of them.
fn levels(text: &str) -> RangeInclusive<usize> {
    let mut ends = text.split('-').map(|n| n.trim().parse::<usize>().ok());
    match (ends.next().flatten(), ends.next().flatten()) {
        (Some(a), Some(z)) => a..=z,
        (Some(a), None) => a..=a,
        _ => LEVELS,
    }
}

impl Plan {
    /// `None` for the code of another field.
    pub fn read(code: &Code) -> Option<Plan> {
        if code.name != "TOC" {
            return None;
        }
        let word = |s: char| code.after(s).filter(|w| !w.is_empty()).map(str::to_string);
        let mut styles = Vec::new();
        for list in code.all('t') {
            // Word parts them as the numbers of the country are parted.
            let sign = if list.contains(';') { ';' } else { ',' };
            let parts: Vec<&str> = list.split(sign).map(str::trim).collect();
            let level = |p: &[&str]| p.get(1).and_then(|l| l.parse().ok()).unwrap_or(1);
            let known = parts.chunks(2).filter(|p| !p[0].is_empty()).map(|p| (p[0].to_string(), level(p)));
            styles.extend(known.filter(|s| LEVELS.contains(&s.1)));
        }
        let captions = word('c').or_else(|| word('a'));
        let entries = code.after('f').map(|kind| {
            let kind = if kind.is_empty() { "C" } else { kind };
            (kind.to_string(), levels(code.after('l').unwrap_or_default()))
        });
        let outline = code.has('u');
        // One that names nothing is about headings.
        let nothing = styles.is_empty() && captions.is_none() && entries.is_none() && !outline;
        let headings = code.after('o').or(nothing.then_some("")).map(levels);
        Some(Plan {
            headings,
            styles,
            semicolons: code.all('t').any(|l| l.contains(';')),
            outline,
            captions,
            of_figures: code.has('c') || code.has('a'),
            bare: word('c').is_none() && code.has('a'),
            entries,
            pageless: code.after('n').map(levels),
            between: word('p'),
            parts: word('s').map(|kind| (kind, word('d').unwrap_or("-".into()))),
            part: word('b'),
            links: code.has('h'),
            web: code.has('z'),
            keeps_tabs: code.has('w'),
            keeps_breaks: code.has('x'),
        })
    }

    /// The code of a field for it, with the switches in the order that Word writes them.
    pub fn code(&self) -> String {
        let range = |r: &RangeInclusive<usize>| match (*r.start(), *r.end()) {
            (1, 9) => String::new(),
            (a, z) => format!("{a}-{z}"),
        };
        let mut code = Code::read("TOC");
        let mut put = |switch: char, word: Option<String>| code.set(switch, word.as_deref());
        put('o', self.headings.as_ref().map(range));
        put('b', self.part.clone());
        put('n', self.pageless.as_ref().map(range));
        put('p', self.between.clone());
        for (switch, on) in [('h', self.links), ('z', self.web)] {
            put(switch, on.then(String::new));
        }
        if !self.styles.is_empty() {
            let semicolons = self.semicolons || self.styles.iter().any(|s| s.0.contains(','));
            let sign = if semicolons { ";" } else { "," };
            let all: Vec<String> = self.styles.iter().map(|(name, level)| format!("{name}{sign}{level}")).collect();
            put('t', Some(all.join(sign)));
        }
        put('u', self.outline.then(String::new));
        if let Some((kind, levels)) = &self.entries {
            put('f', Some(kind.clone()));
            put('l', Some(range(levels)).filter(|l| !l.is_empty()));
        }
        // Captions of one kind can also be among headings.
        put(if self.of_figures && self.bare { 'a' } else { 'c' }, self.captions.clone());
        if let Some((kind, sign)) = &self.parts {
            put('s', Some(kind.clone()));
            put('d', Some(sign.clone()).filter(|s| s != "-"));
        }
        for (switch, on) in [('w', self.keeps_tabs), ('x', self.keeps_breaks)] {
            put(switch, on.then(String::new));
        }
        code.to_string()
    }
}

/// A line of a table.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// What it is about: a paragraph, or a field in one.
    pub about: Range<Pos>,
    /// From 1 on.
    pub level: usize,
    /// The number of the heading, and what stands after that.
    pub label: Option<(String, Suffix)>,
    /// The text, with the look that parts of it have by themselves.
    pub title: Rich,
    /// What stands before the number of the page. `None` when it shows no page.
    pub page: Option<String>,
}

impl Entry {
    /// What stands between the text and the number of the page.
    pub fn before_page(&self, plan: &Plan) -> String {
        let ahead = self.page.as_ref().map(|p| plan.between.clone().unwrap_or("\t".into()) + p);
        ahead.unwrap_or_default()
    }

    /// What it says without the page.
    pub fn text(&self) -> String {
        let label = self.label.as_ref().map(|(l, s)| format!("{l}{}", if *s == Suffix::Tab { '\t' } else { ' ' }));
        label.unwrap_or_default() + &self.title.text()
    }
}

/// Where a paragraph goes on after the pages and columns that begin before its first letter, from a place on.
fn after_breaks(p: &Para, from: usize) -> usize {
    let turns =
        |o: &Obj| o.name() == "w:br" && o.el().is_some_and(|e| matches!(e.attr("w:type"), Some("page" | "column")));
    let first = p.seen_in(from..p.len()).into_iter().find(|(_, c)| !c.is_whitespace()).map_or(from, |f| f.0);
    let before = p.spans().skip_while(|(at, _)| *at < from).take_while(|(at, _)| *at < first);
    before.filter(|(_, r)| r.obj.as_ref().is_some_and(turns)).last().map_or(from, |(at, _)| at + 1)
}

/// The style whose character style a paragraph begins with, from a place on, and where that ends. Word takes such
/// a beginning for a heading, with the text going on after it.
fn begins_with(formats: &Formats, p: &Para, from: usize) -> Option<(Arc<str>, usize)> {
    if !p.runs.iter().any(|r| r.props.has("rStyle")) {
        return None;
    }
    let linked = |r: &Run| {
        let info = formats.info(r.props.el("rStyle")?.val()?)?;
        info.link.clone().filter(|_| info.kind == StyleKind::Character)
    };
    let mut seen = p.seen_in(from..p.len()).into_iter().peekable();
    let mut out: Option<(Arc<str>, usize)> = None;
    for (at, run) in p.spans() {
        let mut shown = false;
        while seen.next_if(|(s, _)| *s < at + run.len).is_some() {
            shown = !run.props.has("vanish");
        }
        if !shown {
            continue;
        }
        match (linked(run), &out) {
            (Some(style), None) => out = Some((style, at + run.len)),
            (Some(style), Some((first, _))) if style == *first => out = Some((style, at + run.len)),
            _ => break,
        }
    }
    out
}

impl Refs<'_> {
    /// What belongs in the table that a field makes, by its place among the fields. `None` for another field.
    pub fn table(&self, n: usize) -> Option<Vec<Entry>> {
        self.listed(&Plan::read(&self.codes[n])?, Some(&self.fields()[n].range))
    }

    /// The same for a plan, with the table for it `besides` the text. `None` when it is about a part that there is not.
    pub fn listed(&self, plan: &Plan, besides: Option<&Range<Pos>>) -> Option<Vec<Entry>> {
        let formats = self.formats;
        let part = self.part(plan.part.as_deref())?;
        let own = besides.map(|r| self.place(r.start).0..self.place(r.end).0);
        let page = |level: usize, place: usize| {
            let shows = !plan.pageless.as_ref().is_some_and(|l| l.contains(&level));
            let number = |(kind, sign): &(String, String)| format!("{}{sign}", self.reached(kind, (place, usize::MAX)));
            shows.then(|| plan.parts.as_ref().map(number).unwrap_or_default())
        };
        let styled: Vec<_> = plan.styles.iter().map(|(s, l)| (self.styles(s), *l)).collect();
        // With names that the document does not have, such as those of Word in another language, nothing can be told.
        let only_styles = plan.headings.is_none() && !plan.outline && plan.captions.is_none() && plan.entries.is_none();
        if only_styles && !styled.is_empty() && styled.iter().all(|(ids, _)| ids.is_empty()) {
            return None;
        }
        // FD-13: beside entries that fields make, levels count only where they are named.
        let all = plan.headings.clone().or((plan.outline && plan.entries.is_none()).then_some(LEVELS));
        let mut known: HashMap<Arc<str>, Option<usize>> = HashMap::new();
        // The entries that fields make, and the captions, by their paragraphs.
        let mut told: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, (f, code)) in self.fields().iter().zip(&self.codes).enumerate() {
            let place = self.place(f.range.start).0;
            let fits = match code.name.as_str() {
                "SEQ" => plan.captions.as_deref().is_some_and(|label| counts(code, label)),
                "TC" => plan.entries.is_some(),
                _ => false,
            };
            if fits && place < self.body().len() {
                told.entry(place).or_default().push(i);
            }
        }
        let mut out = Vec::new();
        for (place, p) in self.body().iter().enumerate() {
            let p: &Arc<Para> = p;
            if own.as_ref().is_some_and(|o| o.contains(&place))
                || (place, p.len()) < part.start
                || (place, 0) >= part.end
            {
                continue;
            }
            let whole = Pos { para: p.id, at: 0 }..Pos { para: p.id, at: p.len() };
            let fields = told.get(&place).map_or(&[][..], Vec::as_slice);
            let of = |name: &'static str| fields.iter().filter(move |n| self.codes[**n].name == name).copied();
            let style = formats.style_of(&p.props);
            let mut of_style = |style: &Arc<str>| {
                let named = styled.iter().find(|(ids, _)| ids.contains(&**style)).map(|s| s.1);
                named.or_else(|| {
                    let of = |s: &Arc<str>| formats.para_over(s, None, &Props::default()).outline.map(|l| l + 1);
                    let level = (*known.entry(style.clone()).or_insert_with(|| of(style)))?;
                    all.as_ref().is_some_and(|a| a.contains(&level)).then_some(level)
                })
            };
            let by_hand = || {
                let level = p.props.el("outlineLvl")?.val()?.parse::<usize>().ok().filter(|l| *l < 9)? + 1;
                (plan.outline && all.as_ref()?.contains(&level)).then_some(level)
            };
            let level = of_style(&style).or_else(by_hand);
            let caption = of("SEQ").next();
            // A heading may stand right after the table.
            let after = besides.filter(|_| own.as_ref().is_some_and(|o| o.end == place));
            let mut whole = after.map_or(whole.start, |t| t.end)..whole.end;
            let mut begun = || {
                let (style, end) = begins_with(formats, p, whole.start.at)?;
                Some((of_style(&style)?, end))
            };
            let begun = if level.is_none() && caption.is_none() { begun() } else { None };
            if let Some((_, end)) = begun {
                whole.end.at = end;
            }
            // A heading that begins with a new page is on that page.
            let turned = Pos { at: after_breaks(p, whole.start.at), ..whole.start };
            let from = match caption.filter(|_| plan.bare) {
                Some(n) => {
                    let end = self.fields()[n].range.end;
                    let first = p.seen_in(end.at..p.len()).into_iter().find(|(_, c)| !c.is_whitespace());
                    Pos { at: first.map_or(p.len(), |f| f.0), ..end }
                }
                None => whole.start,
            };
            if let Some(level) = caption.map(|_| 1).or(level).or(begun.map(|b| b.0)) {
                let title = self.title(p, &(from..whole.end), plan);
                let label = self.label(place).filter(|l| !l.text.is_empty() && caption.is_none() && begun.is_none());
                if !title.is_empty() || label.is_some() {
                    let label = label.map(|l| (l.text.clone(), l.suffix));
                    out.push(Entry { about: turned..whole.end, level, label, title, page: page(level, place) });
                }
            }
            for n in of("TC") {
                let (code, Some((kind, all))) = (&self.codes[n], &plan.entries) else { continue };
                let level = code.after('l').and_then(|l| l.parse().ok()).filter(|l| LEVELS.contains(l)).unwrap_or(1);
                let its = code.after('f').filter(|k| !k.is_empty()).unwrap_or("C");
                if its.eq_ignore_ascii_case(kind) && all.contains(&level) {
                    let page = page(level, place).filter(|_| !code.has('n'));
                    let title = Rich::plain(code.arg().unwrap_or_default());
                    out.push(Entry { about: self.fields()[n].range.clone(), level, label: None, title, page });
                }
            }
        }
        Some(out)
    }

    /// The text of an entry, with what tells some of its letters apart from the rest.
    fn title(&self, p: &Para, range: &Range<Pos>, plan: &Plan) -> Rich {
        let mut out = Rich::default();
        let own = apart(self.formats, p);
        let mut tabs = 0;
        for (c, at) in self.letters(range).unwrap_or_default() {
            let Some(run) = p.run_at(at).filter(|r| !r.props.has("vanish")) else { continue };
            tabs += usize::from(c == '\t');
            let c = match c {
                '-' if run.obj.is_some() => HYPHEN,
                // The first one may part a number from the text.
                '\t' if !plan.keeps_tabs && tabs > 1 => ' ',
                '\n' if !plan.keeps_breaks => ' ',
                c => c,
            };
            out.push(c, &own(&run.props));
        }
        if out.text().trim().is_empty() { Rich::default() } else { out }
    }
}
