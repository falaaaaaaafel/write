//! What can be changed about letters and paragraphs, written as property elements.
//!
//! A change never says more than it must: what the style already does is left out instead of being
//! repeated, so that the text goes on following its style.
use crate::{
    format::*,
    model::Props,
    theme::Paint,
    xml::{El, Node},
};
use std::sync::Arc;

/// A change to how letters look.
#[derive(Clone, Debug, PartialEq)]
pub enum CharChange {
    Bold(bool),
    Italic(bool),
    Strike(bool),
    /// The kind of line as files name it, such as `single` or `wave`.
    Underline(Option<&'static str>),
    Baseline(Baseline),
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
    Tabs(Vec<Tab>),
    /// One step further in or out: a level in a list, a tab stop elsewhere.
    Deeper(bool),
    /// The lines after the first one step further in or out, while the first stays.
    Hang(bool),
    /// The list by number id, and the level.
    List(Option<(i32, usize)>),
    /// A paragraph style by id, in place of what was set by hand.
    Style(Arc<str>),
    /// Back to what the style says.
    Clear,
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

fn only(p: &Props, keys: &[&str]) -> Props {
    p.iter().filter(|(k, _)| keys.contains(k)).map(|(k, v)| (k.to_string(), v.to_string())).collect()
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

fn twentieths(points: f32) -> String {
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
        let look = |p: &Props| self.run(style, cell, p);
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
        let sized = |size: f32| {
            let half = (size.clamp(SIZE_RANGE.0, SIZE_RANGE.1) * 2.0).round();
            both("sz", "szCs", &format!(" w:val=\"{half}\""))
        };
        match change {
            CharChange::Bold(on) => both("b", "bCs", off(*on)),
            CharChange::Italic(on) => both("i", "iCs", off(*on)),
            CharChange::Strike(on) => {
                let p = aim(run, "strike", &format!("<w:strike{}/>", off(*on)));
                aim(&p, "dstrike", "<w:dstrike w:val=\"0\"/>")
            }
            CharChange::Underline(kind) => aim(run, "u", &format!("<w:u w:val=\"{}\"/>", kind.unwrap_or("none"))),
            CharChange::Baseline(b) => {
                let name = match b {
                    Baseline::Normal => "baseline",
                    Baseline::Super => "superscript",
                    Baseline::Sub => "subscript",
                };
                aim(run, "vertAlign", &format!("<w:vertAlign w:val=\"{name}\"/>"))
            }
            CharChange::Font(name) => {
                let old = ["w:ascii", "w:hAnsi", "w:cs", "w:asciiTheme", "w:hAnsiTheme", "w:cstheme", "w:hint"];
                let set = ["w:ascii", "w:hAnsi", "w:cs"].map(|a| (a, name.to_string()));
                aim_at(run, "rFonts", &old, &[&set], |p| {
                    let l = look(p);
                    l.ascii == *name && l.hansi == *name
                })
            }
            CharChange::EastFont(name) => {
                let set = [("w:eastAsia", name.to_string())];
                aim_at(run, "rFonts", &["w:eastAsia", "w:eastAsiaTheme"], &[&set], |p| look(p).east == *name)
            }
            CharChange::Size(size) => sized(*size),
            CharChange::Grow(up) => sized(next_size(look(run).size, *up)),
            CharChange::Nudge(up) => sized(look(run).size + if *up { 1.0 } else { -1.0 }),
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
            ParaChange::Tabs(tabs) => self.set_tabs(style, cell, p, tabs),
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
            let leader = t.leader.filter(|_| kind != "clear").map(|c| match c {
                '-' => "hyphen",
                '_' => "underscore",
                '·' => "middleDot",
                _ => "dot",
            });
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
        let xml = |num: i32, level: usize| {
            format!("<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{num}\"/></w:numPr>")
        };
        let in_lists = self.named("List Paragraph").map(|s| s.id.clone());
        let style = self.style_of(p);
        // The distance from the margin comes with the list.
        let mut out = p.with("ind", None);
        match list {
            Some((num, level)) => {
                out = out.with("numPr", Some(&xml(num, level)));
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
                    out = out.with("numPr", Some(&xml(0, 0)));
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
