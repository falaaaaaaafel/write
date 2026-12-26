//! What can be changed about letters and paragraphs, written as property elements.
//!
//! A change never says more than it must: what the style already does is left out instead of being
//! repeated, so that the text goes on following its style.
use crate::{
    format::*,
    lines::{Edge, Line, ground, set_side},
    lists::list_props,
    model::Props,
    theme::Paint,
    xml::{El, Node},
};
use std::sync::Arc;

/// Letters in another form than they were typed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capitals {
    AsTyped,
    Small,
    All,
}

/// A change to how letters look.
#[derive(Clone, Debug, PartialEq)]
pub enum CharChange {
    Bold(bool),
    Italic(bool),
    Strike(bool),
    DoubleStrike(bool),
    /// The kind of line as files name it, such as `single` or `wave`.
    Underline(Option<&'static str>),
    /// Of the line below the letters, if there is one. `None` stands for the colour of the letters.
    UnderlineColor(Option<Paint>),
    Baseline(Baseline),
    Case(Capitals),
    /// Neither shown nor printed.
    Hidden(bool),
    /// More room between letters, or less, in points.
    Spacing(f32),
    /// Higher than the line they stand on, or lower, in points.
    Raise(f32),
    /// Times their usual width.
    Stretch(f32),
    /// Pairs of letters come closer to each other from this size on.
    Kern(Option<f32>),
    /// A box around the letters.
    Boxed(Option<Line>),
    /// What is behind the letters, in any colour.
    Shade(Option<Paint>),
    Font(Arc<str>),
    /// The font for Chinese, Japanese and Korean only.
    EastFont(Arc<str>),
    Size(f32),
    /// The next size up or down from the usual list.
    Grow(bool),
    /// One point more or less.
    Nudge(bool),
    /// `None` stands for the automatic colour.
    Color(Option<Paint>),
    /// One of [`HIGHLIGHTS`] by name.
    Highlight(Option<&'static str>),
    /// The language that they are in, as files name it.
    Language(Arc<str>),
    /// They run from right to left.
    FromRight(bool),
    /// Nobody looks for mistakes in them.
    Unchecked(bool),
    /// A character style by id, in place of formatting that was set by hand.
    Style(Option<Arc<str>>),
    /// Back to what the style of the paragraph says.
    Clear,
}

/// A change to a paragraph. Lengths are in points.
#[derive(Clone, Debug, PartialEq)]
pub enum ParaChange {
    Align(Align),
    Left(f32),
    Right(f32),
    /// The first line; negative when it hangs out.
    First(f32),
    Before(f32),
    After(f32),
    Line(LineHeight),
    /// No space between paragraphs of the same style.
    Contextual(bool),
    KeepNext(bool),
    KeepLines(bool),
    PageBreakBefore(bool),
    WidowControl(bool),
    /// Lines begin at the right, and so do indents, tab stops and lists.
    FromRight(bool),
    Tabs(Vec<Tab>),
    /// The tab stop at a distance moved, taken away or new, while all others stay. Nothing happens
    /// without one there.
    Stop(Option<f32>, Option<Tab>),
    /// One step further in or out: a level in a list, a tab stop elsewhere.
    Deeper(bool),
    /// The lines after the first one step further in or out, while the first stays.
    Hang(bool),
    /// Lines around the paragraph, and between it and those that look the same.
    Lines(Edge, Option<Line>),
    /// What is behind the paragraph, in any colour.
    Shade(Option<Paint>),
    /// The list by number id, and the level.
    List(Option<(i32, usize)>),
    /// A paragraph style by id, in place of what was set by hand.
    Style(Arc<str>),
    /// Back to what the style says.
    Clear,
}

/// Letters whose look others are to get: what was set by hand, in a paragraph with this style, and what the
/// table around them adds.
#[derive(Clone, Debug)]
pub struct Like {
    pub style: Arc<str>,
    pub cell: Option<Arc<CellText>>,
    pub letters: Props,
    /// The paragraph, when that is to be taken after as well.
    pub para: Option<Props>,
}

/// Sizes to choose from.
pub const SIZES: [f32; 16] =
    [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 72.0];

/// The least and the most that Word allows.
pub const SIZE_RANGE: (f32, f32) = (1.0, 1638.0);

/// Not a matter of looks, so clearing the formatting leaves it.
const RUN_KEEPS: [&str; 10] =
    ["lang", "rtl", "cs", "noProof", "webHidden", "ins", "del", "moveFrom", "moveTo", "rPrChange"];
const PARA_KEEPS: [&str; 6] = ["rPr", "sectPr", "pPrChange", "cnfStyle", "divId", "bidi"];

/// The sides of a paragraph that can have a line, and how far from the text Word puts it.
const PARA_SIDES: [(&str, f32); 5] =
    [("w:top", 1.0), ("w:left", 4.0), ("w:bottom", 1.0), ("w:right", 4.0), ("w:between", 1.0)];

fn line_at(f: &ParaFormat, side: &str) -> Option<Border> {
    match side {
        "w:top" => f.borders.top,
        "w:left" => f.borders.left,
        "w:bottom" => f.borders.bottom,
        "w:right" => f.borders.right,
        _ => f.between,
    }
}

fn only(p: &Props, keys: &[&str]) -> Props {
    p.iter().filter(|(k, _)| keys.contains(k)).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Says of letters what holds where nothing is said about them.
fn unsaid(key: &str) -> Option<String> {
    let value = match key {
        "sz" | "szCs" => "20",
        "spacing" | "position" | "kern" => "0",
        "w" => "100",
        "u" | "highlight" | "bdr" | "em" | "effect" => "none",
        "color" => "auto",
        "vertAlign" => "baseline",
        "shd" => return Some(ground(None).to_string()),
        "b" | "bCs" | "i" | "iCs" | "caps" | "smallCaps" | "strike" | "dstrike" | "outline" | "shadow" | "emboss"
        | "imprint" | "vanish" => "0",
        _ => return None,
    };
    Some(format!("<w:{key} w:val=\"{value}\"/>"))
}

fn next_size(size: f32, up: bool) -> f32 {
    let last = SIZES[SIZES.len() - 1];
    let to = if up {
        SIZES.iter().copied().find(|s| *s > size + 0.01).unwrap_or((size / 10.0).floor() * 10.0 + 10.0)
    } else if size > last {
        ((size / 10.0).ceil() * 10.0 - 10.0).max(last)
    } else {
        SIZES.iter().copied().rev().find(|s| *s < size - 0.01).unwrap_or(size - 1.0)
    };
    to.clamp(SIZE_RANGE.0, SIZE_RANGE.1)
}

pub(crate) fn twentieths(points: f32) -> String {
    format!("{:.0}", points * 20.0)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.03
}

/// Changes attributes of one property. `there` says whether the goal is reached. The attributes in
/// `sets` are set one group after the other until it is, and not at all when it is without them.
fn aim_at(p: &Props, key: &str, drop: &[&str], sets: &[&[(&str, String)]], there: impl Fn(&Props) -> bool) -> Props {
    let mut e = p.el(key).unwrap_or_else(|| El::new(&format!("w:{key}")));
    drop.iter().for_each(|a| e.unset(a));
    let put = |e: &El| p.with(key, (!e.attrs.is_empty()).then(|| e.to_string()).as_deref());
    let mut out = put(&e);
    for group in sets {
        if there(&out) {
            break;
        }
        group.iter().for_each(|(a, v)| e.set(a, v));
        out = put(&e);
    }
    out
}

impl Formats {
    /// The properties of a run after a change. It stands in a paragraph with this style.
    pub fn change_run(&self, style: &str, cell: Option<&CellText>, run: &Props, change: &CharChange) -> Props {
        // How it looks, and how it would if it ran from left to right or from right to left. Files have a font, a size
        // and a weight for both, and what is typed next may run the other way.
        let ways = |p: &Props| {
            ["<w:rtl w:val=\"0\"/>", "<w:rtl/>"]
                .map(|way| self.run(style, cell, &p.with("cs", Some("<w:cs w:val=\"0\"/>")).with("rtl", Some(way))))
        };
        let look = |p: &Props| (self.run(style, cell, p), ways(p));
        let aim = |p: &Props, key: &str, xml: &str| {
            let without = p.with(key, None);
            let with = p.with(key, Some(xml));
            if look(&without) == look(&with) { without } else { with }
        };
        // Arabic, Hebrew and the like have properties of their own, which go along with the others.
        let both = |key: &str, twin: &str, value: &str| {
            let xml = |k: &str| format!("<w:{k}{value}/>");
            let p = aim(run, key, &xml(key));
            if p.has(key) { p.with(twin, Some(&xml(twin))) } else { aim(&p, twin, &xml(twin)) }
        };
        let off = |on: bool| if on { "" } else { " w:val=\"0\"" };
        let flag = |p: &Props, key: &str, on: bool| aim(p, key, &format!("<w:{key}{}/>", off(on)));
        let number = |key: &str, n: f32| aim(run, key, &format!("<w:{key} w:val=\"{n:.0}\"/>"));
        // The line below the letters, wherever it comes from.
        let line =
            || self.letters(style, cell, run).remove("u").filter(|_| self.run(style, cell, run).underline.is_some());
        const INK: [&str; 4] = ["w:color", "w:themeColor", "w:themeTint", "w:themeShade"];
        let sized = |size: &dyn Fn(f32) -> f32| {
            let half = |f: CharFormat| (size(f.size).clamp(SIZE_RANGE.0, SIZE_RANGE.1) * 2.0).round();
            match ways(run).map(half) {
                [a, b] if a == b => both("sz", "szCs", &format!(" w:val=\"{a}\"")),
                [a, b] => {
                    aim(&aim(run, "sz", &format!("<w:sz w:val=\"{a}\"/>")), "szCs", &format!("<w:szCs w:val=\"{b}\"/>"))
                }
            }
        };
        match change {
            CharChange::Bold(on) => both("b", "bCs", off(*on)),
            CharChange::Italic(on) => both("i", "iCs", off(*on)),
            CharChange::Strike(on) => flag(&flag(run, "strike", *on), "dstrike", false),
            CharChange::DoubleStrike(on) => flag(&flag(run, "dstrike", *on), "strike", false),
            CharChange::Underline(None) => aim(run, "u", "<w:u w:val=\"none\"/>"),
            CharChange::Underline(Some(kind)) => {
                let mut e = line().unwrap_or_else(|| El::new("w:u"));
                e.set("w:val", kind);
                aim(run, "u", &e.to_string())
            }
            CharChange::UnderlineColor(paint) => {
                let Some(mut e) = line() else { return run.clone() };
                INK.iter().for_each(|a| e.unset(a));
                let new = paint.map(|p| p.element("w:u", "w:color"));
                new.iter().flat_map(|n| &n.attrs).for_each(|(a, v)| e.set(a, v));
                aim(run, "u", &e.to_string())
            }
            CharChange::Case(form) => {
                let small = flag(run, "smallCaps", *form == Capitals::Small);
                flag(&small, "caps", *form == Capitals::All)
            }
            CharChange::Hidden(on) => flag(run, "vanish", *on),
            CharChange::Language(tag) => {
                let key = lang_key(&self.letters(style, cell, run));
                aim_at(run, "lang", &[key], &[&[(key, tag.to_string())]], |p| {
                    self.proofing(style, cell, p).language.as_ref() == Some(tag)
                })
            }
            // What was set by hand holds this way too.
            CharChange::FromRight(true) => [("b", "bCs"), ("i", "iCs"), ("sz", "szCs")]
                .into_iter()
                .filter_map(|(key, twin)| Some((twin, run.get(key).filter(|_| !run.has(twin))?, key)))
                .fold(flag(run, "rtl", true), |p, (twin, xml, key)| {
                    p.with(twin, Some(&xml.replacen(&format!("<w:{key}"), &format!("<w:{twin}"), 1)))
                }),
            CharChange::FromRight(false) => flag(&run.with("cs", None), "rtl", false),
            CharChange::Unchecked(on) => {
                let without = run.with("noProof", None);
                let there = self.proofing(style, cell, &without).skip == *on;
                if there { without } else { run.with("noProof", Some(&format!("<w:noProof{}/>", off(*on)))) }
            }
            CharChange::Spacing(by) => number("spacing", by * 20.0),
            CharChange::Raise(by) => number("position", by * 2.0),
            CharChange::Stretch(times) => number("w", times * 100.0),
            CharChange::Kern(from) => number("kern", from.unwrap_or(0.0) * 2.0),
            CharChange::Boxed(line) => {
                let none = || El::new("w:bdr").with("w:val", "none");
                aim(run, "bdr", &line.map_or_else(none, |l| l.element("w:bdr", 0.0)).to_string())
            }
            CharChange::Shade(paint) => aim(run, "shd", &ground(*paint).to_string()),
            CharChange::Baseline(b) => {
                let name = match b {
                    Baseline::Normal => "baseline",
                    Baseline::Super => "superscript",
                    Baseline::Sub => "subscript",
                };
                aim(run, "vertAlign", &format!("<w:vertAlign w:val=\"{name}\"/>"))
            }
            CharChange::Font(name) => {
                let old = ["w:ascii", "w:hAnsi", "w:asciiTheme", "w:hAnsiTheme", "w:hint"];
                let set = ["w:ascii", "w:hAnsi"].map(|a| (a, name.to_string()));
                let out = aim_at(run, "rFonts", &old, &[&set], |p| {
                    let [l, _] = ways(p);
                    l.ascii == *name && l.hansi == *name
                });
                // It goes along with the others, or stands alone where only that for right-to-left text differs.
                let along = out.el("rFonts").is_some_and(|e| e.attr("w:ascii").is_some());
                let set = [("w:cs", name.to_string())];
                aim_at(&out, "rFonts", &["w:cs", "w:cstheme"], &[&set], |p| !along && ways(p)[1].complex == *name)
            }
            CharChange::EastFont(name) => {
                let set = [("w:eastAsia", name.to_string())];
                aim_at(run, "rFonts", &["w:eastAsia", "w:eastAsiaTheme"], &[&set], |p| ways(p)[0].east == *name)
            }
            CharChange::Size(size) => sized(&|_| *size),
            CharChange::Grow(up) => sized(&|size| next_size(size, *up)),
            CharChange::Nudge(up) => sized(&|size| size + if *up { 1.0 } else { -1.0 }),
            CharChange::Color(paint) => {
                let auto = || El::new("w:color").with("w:val", "auto");
                aim(run, "color", &paint.as_ref().map_or_else(auto, |p| p.element("w:color", "w:val")).to_string())
            }
            CharChange::Highlight(name) => {
                aim(run, "highlight", &format!("<w:highlight w:val=\"{}\"/>", name.unwrap_or("none")))
            }
            CharChange::Style(None) => run.with("rStyle", None),
            CharChange::Style(Some(id)) => {
                only(run, &RUN_KEEPS).with("rStyle", Some(&El::new("w:rStyle").with("w:val", id).to_string()))
            }
            CharChange::Clear => only(run, &RUN_KEEPS),
        }
    }

    /// The properties of a run that is to look like others.
    pub fn run_like(&self, style: &str, cell: Option<&CellText>, run: &Props, like: &Like) -> Props {
        let new = like.letters.iter().filter(|(k, _)| !RUN_KEEPS.contains(k));
        let mut out = new.fold(only(run, &RUN_KEEPS), |p, (k, xml)| p.with(k, Some(xml)));
        let mut goal = self.letters(&like.style, like.cell.as_deref(), &like.letters);
        let mut have = self.letters(style, cell, &out);
        for all in [&mut goal, &mut have] {
            all.retain(|k, _| k != "rStyle" && !RUN_KEEPS.contains(&&**k));
        }
        // What the styles say differently has to be said by hand.
        for (key, e) in &goal {
            if have.get(key) != Some(e) {
                out = out.with(key, Some(&e.to_string()));
            }
        }
        for key in have.keys().filter(|k| !goal.contains_key(*k)) {
            out = out.with(key, unsaid(key).as_deref());
        }
        out
    }

    /// The properties of a paragraph that is to look like another one.
    pub fn para_like(&self, para: &Props, like: &Props) -> Props {
        let new = like.iter().filter(|(k, _)| !PARA_KEEPS.contains(k));
        new.fold(only(para, &PARA_KEEPS), |p, (k, xml)| p.with(k, Some(xml)))
    }

    /// The properties of a paragraph after a change. `style` is what they are laid over.
    pub fn change_para(&self, style: &str, cell: Option<&CellText>, p: &Props, change: &ParaChange) -> Props {
        let look = |p: &Props| self.para_over(style, cell, p);
        let flag = |key: &str, on: bool| {
            let xml = if on { format!("<w:{key}/>") } else { format!("<w:{key} w:val=\"0\"/>") };
            let (without, with) = (p.with(key, None), p.with(key, Some(&xml)));
            if look(&without) == look(&with) { without } else { with }
        };
        let off = |a| [(a, "0".to_string())];
        match change {
            ParaChange::Align(align) => {
                // In text from right to left, files say “left” for the side where lines begin.
                let name = match (align, look(p).bidi) {
                    (Align::Left, false) | (Align::Right, true) => "left",
                    (Align::Right, false) | (Align::Left, true) => "right",
                    (Align::Center, _) => "center",
                    (Align::Justify, _) => "both",
                    (Align::Distribute, _) => "distribute",
                };
                aim_at(p, "jc", &["w:val"], &[&[("w:val", name.into())]], |p| look(p).align == *align)
            }
            ParaChange::Left(to) => aim_at(
                p,
                "ind",
                &["w:left", "w:start", "w:leftChars", "w:startChars"],
                &[&[("w:left", twentieths(*to))]],
                |p| near(look(p).left, *to),
            ),
            ParaChange::Right(to) => aim_at(
                p,
                "ind",
                &["w:right", "w:end", "w:rightChars", "w:endChars"],
                &[&[("w:right", twentieths(*to))]],
                |p| near(look(p).right, *to),
            ),
            ParaChange::First(to) => {
                let name = if *to < 0.0 { "w:hanging" } else { "w:firstLine" };
                let old = ["w:firstLine", "w:hanging", "w:firstLineChars", "w:hangingChars"];
                aim_at(p, "ind", &old, &[&[(name, twentieths(to.abs()))]], |p| near(look(p).first, *to))
            }
            ParaChange::Before(to) => aim_at(
                p,
                "spacing",
                &["w:before", "w:beforeLines", "w:beforeAutospacing"],
                &[&[("w:before", twentieths(*to))], &off("w:beforeAutospacing"), &off("w:beforeLines")],
                |p| near(look(p).before, *to) && !look(p).before_auto,
            ),
            ParaChange::After(to) => aim_at(
                p,
                "spacing",
                &["w:after", "w:afterLines", "w:afterAutospacing"],
                &[&[("w:after", twentieths(*to))], &off("w:afterAutospacing"), &off("w:afterLines")],
                |p| near(look(p).after, *to) && !look(p).after_auto,
            ),
            ParaChange::Line(to) => {
                let (n, rule) = match to {
                    LineHeight::Multiple(n) => (format!("{:.0}", n * 240.0), "auto"),
                    LineHeight::Exact(n) => (twentieths(*n), "exact"),
                    LineHeight::AtLeast(n) => (twentieths(*n), "atLeast"),
                };
                let set = [("w:line", n), ("w:lineRule", rule.to_string())];
                aim_at(p, "spacing", &["w:line", "w:lineRule"], &[&set], |p| match (look(p).line, *to) {
                    (LineHeight::Multiple(a), LineHeight::Multiple(b)) => (a - b).abs() < 0.003,
                    (LineHeight::Exact(a), LineHeight::Exact(b)) => near(a, b),
                    (LineHeight::AtLeast(a), LineHeight::AtLeast(b)) => near(a, b),
                    _ => false,
                })
            }
            ParaChange::Contextual(on) => flag("contextualSpacing", *on),
            ParaChange::KeepNext(on) => flag("keepNext", *on),
            ParaChange::KeepLines(on) => flag("keepLines", *on),
            ParaChange::PageBreakBefore(on) => flag("pageBreakBefore", *on),
            ParaChange::WidowControl(on) => flag("widowControl", *on),
            ParaChange::FromRight(on) => flag("bidi", *on),
            ParaChange::Tabs(tabs) => self.set_tabs(style, cell, p, tabs),
            ParaChange::Stop(from, to) => {
                let mut tabs = look(p).tabs;
                if from.is_some_and(|from| !tabs.iter().any(|t| near(t.at, from))) {
                    return p.clone();
                }
                tabs.retain(|t| [*from, to.map(|t| t.at)].into_iter().flatten().all(|at| !near(t.at, at)));
                tabs.extend(*to);
                self.set_tabs(style, cell, p, &tabs)
            }
            ParaChange::Deeper(more) => self.deeper(style, cell, p, *more),
            ParaChange::Hang(more) => {
                let now = look(p);
                let first = now.left + now.first;
                let to = if *more { self.stop(now.left, true) } else { self.stop(now.left, false).max(first) };
                if !more && now.first >= 0.0 {
                    return p.clone();
                }
                let out = self.change_para(style, cell, p, &ParaChange::Left(to));
                self.change_para(style, cell, &out, &ParaChange::First(first - to))
            }
            ParaChange::Lines(edge, line) => {
                let mut out = p.clone();
                for (side, room) in PARA_SIDES.into_iter().filter(|(s, _)| edge.has(s)) {
                    let new = match line {
                        Some(l) => l.element(side, line_at(&look(&out), side).map_or(room, |old| old.space)),
                        None => El::new(side).with("w:val", "nil"),
                    };
                    let (mut without, mut with) = (out.clone(), out);
                    set_side(&mut without, "pBdr", side, None);
                    set_side(&mut with, "pBdr", side, Some(new));
                    let same = line_at(&look(&without), side) == line_at(&look(&with), side);
                    out = if same { without } else { with };
                }
                out
            }
            ParaChange::Shade(paint) => {
                let (without, with) = (p.with("shd", None), p.with("shd", Some(&ground(*paint).to_string())));
                if look(&without).shade == look(&with).shade { without } else { with }
            }
            ParaChange::List(list) => self.set_list(p, *list),
            ParaChange::Style(id) => {
                let xml = El::new("w:pStyle").with("w:val", id).to_string();
                only(p, &PARA_KEEPS).with("pStyle", (!self.is_default(id)).then_some(&xml))
            }
            ParaChange::Clear => only(p, &[&PARA_KEEPS[..], &["pStyle"]].concat()),
        }
    }

    fn set_tabs(&self, style: &str, cell: Option<&CellText>, p: &Props, tabs: &[Tab]) -> Props {
        let without = p.with("tabs", None);
        let base = self.para_over(style, cell, &without).tabs;
        let stop = |t: &Tab, kind: Option<&str>| {
            let kind = kind.unwrap_or(match t.align {
                TabAlign::Left => "left",
                TabAlign::Center => "center",
                TabAlign::Right => "right",
                TabAlign::Decimal => "decimal",
                TabAlign::Bar => "bar",
            });
            let e = El::new("w:tab").with("w:val", kind);
            let leader = t.leader.filter(|_| kind != "clear").and_then(leader_name);
            leader.into_iter().fold(e, |e, l| e.with("w:leader", l)).with("w:pos", twentieths(t.at))
        };
        let same = |a: &Tab, b: &Tab| near(a.at, b.at) && a.align == b.align && a.leader == b.leader;
        let gone =
            base.iter().filter(|b| !tabs.iter().any(|t| near(t.at, b.at))).map(|b| (b.at, stop(b, Some("clear"))));
        let new = tabs.iter().filter(|t| !base.iter().any(|b| same(t, b))).map(|t| (t.at, stop(t, None)));
        let mut all: Vec<_> = gone.chain(new).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        if all.is_empty() {
            return without;
        }
        let mut e = El::new("w:tabs");
        e.kids = all.into_iter().map(|(_, t)| Node::El(t)).collect();
        p.with("tabs", Some(&e.to_string()))
    }

    /// The usual tab stop after this distance, or the one before.
    fn stop(&self, from: f32, more: bool) -> f32 {
        let steps = from / self.default_tab;
        match more {
            true => ((steps + 0.01).floor() + 1.0) * self.default_tab,
            false if from <= 0.0 => from,
            false => ((steps - 0.01).ceil() - 1.0).max(0.0) * self.default_tab,
        }
    }

    fn deeper(&self, style: &str, cell: Option<&CellText>, p: &Props, more: bool) -> Props {
        let now = self.para_over(style, cell, p);
        let Some((num, level)) = now.list else {
            return self.change_para(style, cell, p, &ParaChange::Left(self.stop(now.left, more)));
        };
        let to = if more { (level + 1).min(8) } else { level.saturating_sub(1) };
        if to == level || self.numbering.level(num, to).is_none() {
            return p.clone();
        }
        // Where levels go with styles, such as headings, the style changes and brings the level.
        let linked = self.numbering.level(num, to).and_then(|l| l.style.clone()).filter(|s| self.info(s).is_some());
        match linked {
            Some(s) if !p.has("numPr") => {
                p.with("ind", None).with("pStyle", Some(&El::new("w:pStyle").with("w:val", s).to_string()))
            }
            _ => self.set_list(p, Some((num, to))),
        }
    }

    fn set_list(&self, p: &Props, list: Option<(i32, usize)>) -> Props {
        let in_lists = self.named("List Paragraph").map(|s| s.id.clone());
        let style = self.style_of(p);
        // The distance from the margin comes with the list.
        let mut out = p.with("ind", None);
        match list {
            Some((num, level)) => {
                out = out.with("numPr", Some(&list_props(num, level)));
                if let Some(id) = in_lists.filter(|_| self.is_default(&style)) {
                    out = out.with("pStyle", Some(&El::new("w:pStyle").with("w:val", id).to_string()));
                }
            }
            None => {
                out = out.with("numPr", None);
                if in_lists.is_some_and(|id| id == style) {
                    out = out.with("pStyle", None);
                }
                // A list that comes with the style needs to be told that it does not count here.
                if self.para(&out, None).list.is_some() {
                    out = out.with("numPr", Some(&list_props(0, 0)));
                }
            }
        }
        out
    }

    /// The style that paragraphs have when the file names none.
    pub fn is_default(&self, style: &str) -> bool {
        **self.default_style() == *style
    }

    pub fn named(&self, name: &str) -> Option<&StyleInfo> {
        self.list.iter().find(|s| s.name.eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::next_size;

    #[test]
    fn sizes_step_through_the_usual_list() {
        let steps = |from: f32, up: bool| {
            (0..4).scan(from, |s, _| Some(*s).inspect(|_| *s = next_size(*s, up))).skip(1).collect::<Vec<_>>()
        };
        assert_eq!(steps(11.0, true), [12.0, 14.0, 16.0]);
        assert_eq!(steps(10.5, false), [10.0, 9.0, 8.0]);
        assert_eq!(steps(8.0, false), [7.0, 6.0, 5.0]);
        assert_eq!(steps(48.0, true), [72.0, 80.0, 90.0]);
        assert_eq!(steps(95.0, false), [90.0, 80.0, 72.0]);
        assert_eq!(next_size(1.0, false), 1.0);
    }
}
