//! Turns the text of a paragraph into clusters, the smallest pieces a line can be made of.
//!
//! What the reader sees differs from what is stored: field codes are hidden, page numbers are
//! filled in, capitals replace small letters. Every cluster remembers which characters of the
//! document it stands for, so that a click on it finds its way back.
use crate::{
    fonts::{FaceId, Fonts, heights, symbol},
    leader::Leader,
    object::{Drawing, Place, read_drawing},
    running::{Told, told},
};
use harfrust::{Buffer, Direction, Feature, ShapeOptions, ShaperFont, Tag};
use std::{collections::HashMap, ops::Range, sync::Arc};
use unicode_bidi::{BidiClass, bidi_class};
use unicode_script::{Script, UnicodeScript};
use write_doc::{
    NoteRef, RtlScript, Snapshot,
    code::Code,
    depths,
    field::{self, Field, LinkTo},
    format::{Baseline, CellText, CharFormat, Formats, ParaFormat, Rgb, TabAlign, leader},
    model::{NodeId, OBJECT, Obj, ObjKind, Para, Props},
    numbering::{Label, Suffix},
};

/// How a cluster is drawn and how much height it asks for. Sizes are in points.
#[derive(Clone, Debug)]
pub struct Look {
    pub format: Arc<CharFormat>,
    pub face: FaceId,
    /// Size the letters are drawn at, which is smaller for small capitals and raised text.
    pub size: f32,
    /// How far the letters stand above the baseline of the line.
    pub rise: f32,
    /// What the line must leave above and below its baseline.
    pub up: f32,
    pub down: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Force {
    Line,
    Column,
    Page,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Space,
    Tab,
    /// Only shows when a line ends here; its width and glyph are those of the hyphen it then shows.
    SoftHyphen,
    Break(Force),
    Object(u16),
}

#[derive(Clone, Debug)]
pub struct Cluster {
    /// The first character of the paragraph it stands for, and how many.
    pub at: u32,
    pub len: u16,
    pub look: u16,
    pub kind: Kind,
    /// Width in points.
    pub width: f32,
    pub glyphs: Range<u32>,
    /// Whether a line may end after it.
    pub breaks: bool,
    /// Whether it can take extra space when the line is stretched to both margins.
    pub stretch: bool,
    /// Odd levels run from right to left.
    pub level: u8,
}

/// A letter shape, placed relative to the left edge of its cluster on the baseline.
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub id: u32,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub enum Object {
    Drawing(Arc<Drawing>),
    /// The line above footnotes. `None` runs across the whole column.
    Rule(Option<f32>),
    /// A tab to a place of the margins instead of a tab stop: 0 start, 1 centre, 2 end. A sign can fill the space.
    Align(u8, Option<char>),
}

#[derive(Debug)]
pub struct Shaped {
    pub clusters: Vec<Cluster>,
    pub glyphs: Vec<Glyph>,
    pub looks: Vec<Look>,
    pub objects: Vec<Object>,
    /// Drawings that float, with the character that holds them.
    pub anchors: Vec<(u32, Arc<Drawing>)>,
    pub notes: Vec<(u32, NoteRef)>,
    /// Points and commas in the text, for lining up decimal numbers. Empty without such tabs.
    pub points: Vec<(u32, char)>,
    /// The signs that the tabs in the text may need.
    pub leaders: Vec<Leader>,
    /// The look of the paragraph mark, which gives an empty line its height.
    pub mark: Look,
    /// Length of the paragraph in characters.
    pub len: u32,
    /// Clusters of the list label at the start, which are not part of the text.
    pub label: usize,
    /// How far in front of its place the label begins.
    pub back: f32,
    /// What the list label says.
    pub said: String,
    /// What is shown in place of a character that has no text of its own, such as a page number.
    pub stands: Vec<(u32, String)>,
    /// Whether the text depends on the page it is on.
    pub paged: bool,
    /// Nothing of it shows: the text and the mark are hidden.
    pub hidden: bool,
    /// Some of it is hidden, and may be shown all the same.
    pub hides: bool,
}

impl Shaped {
    /// The pictures and shapes that belong to the paragraph, with the character that holds each.
    pub fn drawings(&self) -> impl Iterator<Item = (u32, &Arc<Drawing>)> {
        let inline = self.clusters.iter().filter_map(|c| match c.kind {
            Kind::Object(n) => match &self.objects[usize::from(n)] {
                Object::Drawing(d) => Some((c.at, d)),
                _ => None,
            },
            _ => None,
        });
        inline.chain(self.anchors.iter().map(|(at, d)| (*at, d)))
    }
}

/// What stands in for page numbers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PageValues {
    pub page: i32,
    pub format: Arc<str>,
    /// The number of the chapter with the sign after it, if pages show that.
    pub chapter: Arc<str>,
    pub pages: i32,
    pub section_pages: i32,
    /// The number of the section.
    pub section: i32,
    /// What fields show that are about the text of the page. Only headers and footers have such fields.
    pub told: Option<Told>,
}

/// Everything besides the paragraph itself that decides what it looks like.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub snap: &'a Snapshot,
    pub formats: &'a Formats,
    /// The part the paragraph is stored in, for links to images.
    pub part: &'a str,
    pub cell: Option<&'a CellText>,
    pub label: Option<&'a Label>,
    /// Marks of footnotes and endnotes by reference.
    pub marks: &'a HashMap<NoteRef, String>,
    /// The mark of the note this paragraph is in.
    pub own_mark: Option<&'a str>,
    pub values: &'a PageValues,
    /// Colour of text that does not state one, for text on coloured shapes.
    pub ink: Option<Rgb>,
    /// Hidden letters show like all others.
    pub reveal: bool,
}

/// One character as shown.
#[derive(Clone, Copy)]
struct Shown {
    c: char,
    at: u32,
    /// Index into the list of formats.
    format: u16,
    small: bool,
    kind: Kind,
}

struct Display {
    para: NodeId,
    shown: Vec<Shown>,
    formats: Vec<Arc<CharFormat>>,
    objects: Vec<Object>,
    anchors: Vec<(u32, Arc<Drawing>)>,
    notes: Vec<(u32, NoteRef)>,
    /// The characters whose place a page number and the like takes.
    replaced: Vec<u32>,
    paged: bool,
    hides: bool,
}

/// A field in a paragraph that is laid out.
struct Shows {
    field: Field,
    /// Write works out what it shows, and does not take the stored result.
    computed: bool,
    /// The text that is still to be shown for that.
    value: Option<String>,
}

impl Shows {
    /// Whether what stands here is not to be seen: the code, or a result that Write knows better.
    fn hides(&self, at: usize) -> bool {
        self.field.range.contains(&at) && (at < self.field.result.start || self.computed)
    }

    /// The new value goes where the first text of the result is, or else to the end of the field.
    fn value_at(&mut self, at: usize, text: bool) -> Option<String> {
        let r = &self.field.result;
        if text && r.contains(&at) || r.end == at { self.value.take() } else { None }
    }
}

impl Display {
    fn format(&mut self, f: &Arc<CharFormat>) -> u16 {
        if let Some(i) = self.formats.iter().rposition(|g| Arc::ptr_eq(f, g)) {
            return i as u16;
        }
        self.formats.push(f.clone());
        (self.formats.len() - 1).min(usize::from(u16::MAX)) as u16
    }

    fn push(&mut self, c: char, at: u32, f: &Arc<CharFormat>, kind: Kind) {
        let format = self.format(f);
        let (c, small) = if f.small_caps && !f.caps && c.is_lowercase() { (c, true) } else { (c, false) };
        if (f.caps || small) && c.is_lowercase() {
            // One letter can turn into two, as in German.
            for u in c.to_uppercase() {
                self.shown.push(Shown { c: u, at, format, small, kind });
            }
        } else {
            self.shown.push(Shown { c, at, format, small, kind });
        }
    }

    fn text(&mut self, s: &str, at: u32, f: &Arc<CharFormat>) {
        for c in s.chars() {
            let kind = match c {
                '\t' => Kind::Tab,
                '\n' => Kind::Break(Force::Line),
                ' ' | '\u{3000}' => Kind::Space,
                '\u{AD}' => Kind::SoftHyphen,
                _ => Kind::Text,
            };
            self.push(c, at, f, kind);
        }
    }

    fn object(&mut self, o: Object, at: u32, f: &Arc<CharFormat>) {
        let n = self.objects.len().min(usize::from(u16::MAX)) as u16;
        self.objects.push(o);
        self.push(OBJECT, at, f, Kind::Object(n));
    }
}

impl PageValues {
    /// The number of the page as it shows.
    pub(crate) fn number(&self, format: &str) -> String {
        self.coded(&Code::default(), format)
    }

    /// The same in a field that may say more about its looks.
    fn coded(&self, code: &Code, format: &str) -> String {
        format!("{}{}", self.chapter, code.number(self.page, format))
    }
}

fn field_value(f: &Field, v: &PageValues) -> Option<String> {
    let count = match f.name().as_str() {
        "PAGE" => None,
        "NUMPAGES" => Some(v.pages),
        "SECTIONPAGES" => Some(v.section_pages),
        "SECTION" => Some(v.section),
        "STYLEREF" => return told(v.told.as_ref()?, f),
        _ => return None,
    };
    let code = f.parts();
    Some(match count {
        Some(n) => code.number(n, "decimal"),
        None => v.coded(&code, &v.format),
    })
}

/// The links of a table of contents, which look like the text around them.
fn plain_links(p: &Para) -> Vec<Range<usize>> {
    let of_contents = |f: &Field| f.code.contains("_Toc") && field::leads(f).is_some_and(|to| to.is_of_contents());
    let mut out: Vec<_> = p.fields().into_iter().filter(of_contents).map(|f| f.result).collect();
    let mut open = Vec::new();
    for (at, run) in p.spans() {
        let Some(o) = &run.obj else { continue };
        match o.kind {
            ObjKind::Open => {
                let to = |o: &Obj| Some(LinkTo::Bookmark(o.el()?.attr("w:anchor")?.into()));
                let of_contents = o.name() == "w:hyperlink" && to(o).is_some_and(|to| to.is_of_contents());
                open.push(of_contents.then_some(at));
            }
            ObjKind::Close => out.extend(open.pop().flatten().map(|from| from..at)),
            _ => {}
        }
    }
    out
}

/// Works out what a paragraph shows.
fn display(p: &Para, a: &Around, style: &str) -> Display {
    let mut d = Display {
        para: p.id,
        shown: Vec::with_capacity(p.text.len()),
        formats: vec![],
        objects: vec![],
        anchors: vec![],
        notes: vec![],
        replaced: Vec::new(),
        paged: false,
        hides: false,
    };
    let mut cache: Vec<(Props, Arc<CharFormat>)> = Vec::new();
    // A field that never ends in this paragraph must not swallow the rest of it (FD-03).
    let shows = |field: Field| {
        let value = field_value(&field, a.values);
        Shows { computed: value.is_some(), value, field }
    };
    let mut fields: Vec<Shows> = p.fields_begun().into_iter().map(shows).collect();
    let follows = |f: &Shows| f.computed || a.values.told.is_some() && f.field.name() == "STYLEREF";
    d.paged = fields.iter().any(follows);
    // What another field hides is not shown, whatever its value. Those around others come later.
    for i in 0..fields.len() {
        let at = fields[i].field.range.start;
        if fields[i + 1..].iter().any(|outer| outer.hides(at)) {
            fields[i].value = None;
        }
    }
    // Wrappers around text, and whether they hide it, as those around deletions do.
    let mut wraps: Vec<bool> = Vec::new();
    let plain = plain_links(p);
    let link = a.formats.named("Hyperlink").filter(|_| !plain.is_empty()).map(|s| s.id.clone());
    let mut chars = p.text.chars();
    for (start, run) in p.spans() {
        let at = start as u32;
        let props = match link.as_deref().filter(|_| plain.iter().any(|r| r.contains(&start))) {
            Some(id) if run.props.el("rStyle").is_some_and(|e| e.val() == Some(id)) => &run.props.with("rStyle", None),
            _ => &run.props,
        };
        let format = match cache.iter().find(|(of, _)| of == props) {
            Some((_, f)) => f.clone(),
            None => {
                let mut f = a.formats.run(style, a.cell, props);
                if f.color.is_none() {
                    f.color = a.ink;
                }
                let f = Arc::new(f);
                cache.push((props.clone(), f.clone()));
                f
            }
        };
        let gone = wraps.contains(&true);
        d.hides |= format.hidden;
        let unseen = format.hidden && !a.reveal;
        let hidden = gone || unseen || fields.iter().any(|f| f.hides(start));
        if !gone
            && !unseen
            && let Some(v) = fields.iter_mut().find_map(|f| f.value_at(start, run.obj.is_none()))
        {
            d.text(&v, at, &format);
            d.replaced.extend(run.obj.is_none().then_some(at));
        }
        let Some(obj) = &run.obj else {
            let text: String = chars.by_ref().take(run.len).collect();
            if hidden {
                continue;
            }
            for (i, c) in text.chars().enumerate() {
                let kind = match c {
                    '\t' => Kind::Tab,
                    '\n' => Kind::Break(Force::Line),
                    ' ' | '\u{3000}' => Kind::Space,
                    '\u{AD}' => Kind::SoftHyphen,
                    _ => Kind::Text,
                };
                d.push(c, at + i as u32, &format, kind);
            }
            continue;
        };
        chars.next();
        match (obj.kind, obj.name()) {
            (ObjKind::Open, name) => wraps.push(matches!(name, "w:del" | "w:moveFrom")),
            (ObjKind::Close, _) => drop(wraps.pop()),
            _ if hidden => {}
            (ObjKind::InRun, name) => in_run(&mut d, name, obj, at, &format, a),
            (_, "m:oMath" | "m:oMathPara") => {
                if let Some(e) = obj.el() {
                    let mut text = String::new();
                    math_text(&e, &mut text);
                    let mut f = (*format).clone();
                    f.ascii = "Cambria Math".into();
                    f.hansi = f.ascii.clone();
                    f.italic = true;
                    d.text(&text, at, &Arc::new(f));
                }
            }
            _ => {}
        }
    }
    d
}

fn in_run(d: &mut Display, name: &str, obj: &Obj, at: u32, format: &Arc<CharFormat>, a: &Around) {
    let el = || obj.el();
    match name {
        "w:br" => {
            let force = match el().as_ref().and_then(|e| e.attr("w:type")) {
                Some("page") => Force::Page,
                Some("column") => Force::Column,
                _ => Force::Line,
            };
            d.push('\n', at, format, Kind::Break(force));
        }
        "w:cr" => d.push('\n', at, format, Kind::Break(Force::Line)),
        "w:tab" => d.push('\t', at, format, Kind::Tab),
        "w:ptab" => {
            let to = match el().as_ref().and_then(|e| e.attr("w:alignment")) {
                Some("center") => 1,
                Some("right") => 2,
                _ => 0,
            };
            d.object(Object::Align(to, el().as_ref().and_then(leader)), at, format);
        }
        "w:noBreakHyphen" => d.push('\u{2011}', at, format, Kind::Text),
        "w:softHyphen" => d.push('\u{AD}', at, format, Kind::SoftHyphen),
        "w:sym" => {
            let Some(e) = el() else { return };
            let code = e.attr("w:char").and_then(|c| u32::from_str_radix(c, 16).ok()).and_then(char::from_u32);
            let font: Arc<str> = e.attr("w:font").unwrap_or(&format.ascii).into();
            if let Some(c) = code {
                let mut f = (**format).clone();
                (f.ascii, f.hansi, f.east, f.complex) = (font.clone(), font.clone(), font.clone(), font);
                d.push(c, at, &Arc::new(f), Kind::Text);
            }
        }
        "w:footnoteReference" | "w:endnoteReference" => {
            let Some(e) = el() else { return };
            let Some((note, _)) = NoteRef::read(&e) else { return };
            if let Some(mark) = a.marks.get(&note) {
                d.text(mark, at, format);
            }
            d.notes.push((at, note));
        }
        "w:footnoteRef" | "w:endnoteRef" => {
            if let Some(m) = a.own_mark {
                d.text(m, at, format);
            }
        }
        "w:pgNum" => {
            d.paged = true;
            d.text(&a.values.number(&a.values.format), at, format);
        }
        "w:separator" => d.object(Object::Rule(Some(144.0)), at, format),
        "w:continuationSeparator" => d.object(Object::Rule(None), at, format),
        "w:ruby" => {
            if let Some(base) = el().as_ref().and_then(|e| e.get("w:rubyBase")) {
                d.text(&base.text(), at, format);
            }
        }
        "w:drawing" | "w:pict" | "w:object" | "mc:AlternateContent" => {
            let Some(drawing) = el().and_then(|e| read_drawing(&e, a.snap, a.part, (d.para, at))).map(Arc::new) else {
                return;
            };
            match drawing.place {
                Place::Inline => d.object(Object::Drawing(drawing), at, format),
                Place::Anchor(_) => d.anchors.push((at, drawing)),
            }
        }
        _ => {}
    }
}

/// The characters of an equation, written on one line.
fn math_text(e: &write_doc::xml::El, out: &mut String) {
    let wrap = |out: &mut String, e: Option<&write_doc::xml::El>| {
        let mut inner = String::new();
        if let Some(e) = e {
            math_text(e, &mut inner);
        }
        if inner.chars().count() > 1 && inner.contains([' ', '+', '-', '−', '=', '/', '*']) {
            out.push_str(&format!("({inner})"));
        } else {
            out.push_str(&inner);
        }
    };
    for k in e.els() {
        match k.name.as_str() {
            "m:t" => out.push_str(&k.text()),
            "m:f" => {
                wrap(out, k.get("m:num"));
                out.push('/');
                wrap(out, k.get("m:den"));
            }
            "m:sSup" => {
                wrap(out, k.get("m:e"));
                out.push('^');
                wrap(out, k.get("m:sup"));
            }
            "m:sSub" => {
                wrap(out, k.get("m:e"));
                out.push('_');
                wrap(out, k.get("m:sub"));
            }
            "m:rad" => {
                out.push('√');
                wrap(out, k.get("m:e"));
            }
            "m:nary" => {
                let c = k.path(&["m:naryPr", "m:chr"]).and_then(|c| c.attr("m:val")).unwrap_or("∫");
                out.push_str(c);
                wrap(out, k.get("m:sub"));
                wrap(out, k.get("m:sup"));
                wrap(out, k.get("m:e"));
            }
            "m:d" => {
                out.push('(');
                k.els().filter(|x| x.name == "m:e").for_each(|x| math_text(x, out));
                out.push(')');
            }
            _ => math_text(k, out),
        }
    }
}

/// Which of the four fonts of a format a character uses (ST-13).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Slot {
    Ascii,
    HAnsi,
    East,
    Complex,
}

fn slot(c: char) -> Slot {
    match c as u32 {
        0..=0x7F => Slot::Ascii,
        0x80..=0x58F => Slot::HAnsi,
        // The font for right-to-left text is for what a file says is such text, and not for its letters. Then all four
        // are that one.
        0x590..=0x7BF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFE => Slot::Ascii,
        0x900..=0xEFF | 0x1000..=0x109F | 0x1780..=0x17FF => Slot::Complex,
        0x1100..=0x11FF
        | 0x2E80..=0xA4CF
        | 0xA960..=0xA97F
        | 0xAC00..=0xD7FF
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFFEF
        | 0x20000..=0x3FFFF => Slot::East,
        _ => Slot::HAnsi,
    }
}

/// Part of the full size that raised and lowered text is drawn at.
const SMALL_SCRIPT: f32 = 0.65;

/// Turns formats into looks, remembering the ones already made.
struct Looks<'a> {
    fonts: &'a mut Fonts,
    formats: &'a [Arc<CharFormat>],
    made: HashMap<(u16, Slot, bool), u16>,
    other: HashMap<(u16, FaceId), u16>,
    list: Vec<Look>,
}

impl Looks<'_> {
    fn of(&mut self, format: u16, slot: Slot, small: bool) -> Option<u16> {
        if let Some(l) = self.made.get(&(format, slot, small)) {
            return Some(*l);
        }
        let look = look(self.fonts, &self.formats[usize::from(format)], slot, small)?;
        self.list.push(look);
        let n = (self.list.len() - 1) as u16;
        self.made.insert((format, slot, small), n);
        Some(n)
    }
    /// The same look with a face that has the character.
    fn with(&mut self, base: u16, face: FaceId) -> u16 {
        if let Some(l) = self.other.get(&(base, face)) {
            return *l;
        }
        let mut look = self.list[usize::from(base)].clone();
        // The height stays that of the font asked for, since the one Word would take is not known.
        look.face = face;
        self.list.push(look);
        let n = (self.list.len() - 1) as u16;
        self.other.insert((base, face), n);
        n
    }
}

fn look(fonts: &mut Fonts, f: &Arc<CharFormat>, slot: Slot, small: bool) -> Option<Look> {
    let name = match slot {
        Slot::Ascii => &f.ascii,
        Slot::HAnsi => &f.hansi,
        Slot::East => &f.east,
        Slot::Complex => &f.complex,
    };
    let size = f.size;
    let id = fonts.named(name, f.bold, f.italic)?;
    let face = fonts.face(id);
    // Raised and lowered text does not make the line taller, but moved text does (LH-11).
    let own = face.family.eq_ignore_ascii_case(name.trim());
    let (up, down) = heights(name).filter(|_| !own).unwrap_or((face.ascent, face.descent));
    // Small capitals leave the line as high as letters of the whole size (LH-17).
    let (up, down) = (up * size + f.raise, down * size - f.raise);
    // KE-04
    let size = if small { (size * 0.8 * 2.0).round() / 2.0 } else { size };
    let (drawn, rise) = match f.baseline {
        Baseline::Normal => (size, 0.0),
        Baseline::Super => (size * SMALL_SCRIPT, size * 0.35),
        Baseline::Sub => (size * SMALL_SCRIPT, size * -0.14),
    };
    Some(Look { format: f.clone(), face: id, size: drawn, rise: rise + f.raise, up, down })
}

/// Scripts whose letters join or reorder, for which Word always applies the font's own rules.
fn is_complex(s: Script) -> bool {
    !matches!(
        s,
        Script::Latin
            | Script::Greek
            | Script::Cyrillic
            | Script::Common
            | Script::Inherited
            | Script::Han
            | Script::Hiragana
            | Script::Katakana
            | Script::Hangul
            | Script::Bopomofo
            | Script::Armenian
            | Script::Georgian
    )
}

pub fn is_ideograph(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x2FFF | 0x3040..=0x30FF | 0x3100..=0x9FFF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0x20000..=0x3FFFF)
}

/// Shapes a paragraph. `None` only when there is no font at all.
pub fn shape(p: &Para, format: &ParaFormat, a: &Around, fonts: &mut Fonts) -> Option<Shaped> {
    let mut d = display(p, a, &format.style);
    let mut mark_format = a.formats.mark(&format.style, a.cell, &p.props);
    if mark_format.color.is_none() {
        mark_format.color = a.ink;
    }
    let hidden = d.shown.is_empty() && mark_format.hidden && !a.reveal && d.anchors.is_empty();
    let hides = d.hides || mark_format.hidden;
    // The list label goes in front, as text that no character stands for.
    let mut label_len = 0;
    let mut said = String::new();
    if let Some(label) = a.label {
        let f = Arc::new(a.formats.label(&format.style, a.cell, &p.props, label));
        let text = std::mem::take(&mut d.shown);
        d.text(&label.text, 0, &f);
        if !(label.text.is_empty() && d.shown.is_empty()) || label.suffix == Suffix::Tab {
            match label.suffix {
                Suffix::Tab => d.push('\t', 0, &f, Kind::Tab),
                Suffix::Space => d.push(' ', 0, &f, Kind::Space),
                Suffix::Nothing => {}
            }
        }
        label_len = d.shown.len();
        // Bullets are often signs that only mean something in their own font.
        said = if label.bullet { "•".into() } else { label.text.clone() };
        d.shown.extend(text);
    }
    let stands = stands(p, &d, label_len);

    let text: String = d.shown.iter().map(|s| s.c).collect();
    let breaks = break_places(&d.shown, &text, a.formats.mode);
    let levels = levels(&d, &text, format.bidi);

    // Pick a look for every character, then shape stretches that share one.
    let mut looks = Looks { fonts, formats: &d.formats, made: HashMap::new(), other: HashMap::new(), list: vec![] };
    let mut chosen: Vec<(u16, char, Script)> = Vec::with_capacity(d.shown.len());
    let mut script = Script::Common;
    let mut words = Words::new(&d);
    for (i, s) in d.shown.iter().enumerate() {
        let f = &d.formats[usize::from(s.format)];
        let slot = slot(s.c);
        let mut look = looks.of(s.format, slot, s.small)?;
        let mut c = s.c;
        if let Some(face) = words.face(i, looks.fonts) {
            look = looks.with(look, face);
        } else if matches!(s.kind, Kind::Text | Kind::Space) {
            let face = looks.list[usize::from(look)].face;
            let named = if slot == Slot::Ascii { &f.ascii } else { &f.hansi };
            if let Some(u) = symbol(named, c) {
                c = u;
            } else if ('\u{F000}'..='\u{F0FF}').contains(&c) && !looks.fonts.face(face).has(c) {
                c = '•';
            }
            if !looks.fonts.face(face).has(c) {
                // A hyphen that holds words together looks like any other hyphen.
                if c == '\u{2011}' {
                    c = '-';
                } else if matches!(c, '\u{A0}' | '\u{202F}' | '\u{2007}') {
                    c = ' ';
                }
                if !looks.fonts.face(face).has(c)
                    && !is_ignorable(c)
                    && let Some(other) = looks.fonts.fallback(c, f.bold, f.italic)
                {
                    look = looks.with(look, other);
                }
            }
        }
        match c.script() {
            Script::Common | Script::Inherited | Script::Unknown => {}
            s => script = s,
        }
        chosen.push((look, c, script));
    }
    // Characters before the first letter take the script of that letter.
    if let Some(first) = chosen.iter().map(|c| c.2).find(|s| *s != Script::Common) {
        chosen.iter_mut().take_while(|c| c.2 == Script::Common).for_each(|c| c.2 = first);
    }

    let decimal = format.tabs.iter().any(|t| t.align == TabAlign::Decimal);
    let points = if decimal {
        let mut p: Vec<(u32, char)> =
            d.shown.iter().filter(|s| matches!(s.c, '.' | ',')).map(|s| (s.at, s.c)).collect();
        p.dedup();
        p
    } else {
        vec![]
    };
    let mut out = Shaped {
        points,
        clusters: Vec::with_capacity(d.shown.len()),
        glyphs: Vec::with_capacity(d.shown.len()),
        looks: vec![],
        objects: vec![],
        leaders: vec![],
        anchors: d.anchors,
        notes: d.notes,
        mark: look(looks.fonts, &Arc::new(mark_format), Slot::Ascii, false)?,
        len: p.len() as u32,
        label: 0,
        back: 0.0,
        said,
        stands,
        paged: d.paged,
        hidden,
        hides,
    };
    let mut buffer = Buffer::new();
    let mut i = 0;
    while i < d.shown.len() {
        if i == label_len {
            out.label = out.clusters.len();
        }
        let s = d.shown[i];
        let (look, _, script) = chosen[i];
        if !matches!(s.kind, Kind::Text | Kind::Space) {
            let mut width = match s.kind {
                Kind::Object(n) => match &d.objects[usize::from(n)] {
                    Object::Drawing(d) => d.size.0,
                    Object::Rule(w) => w.unwrap_or(0.0),
                    Object::Align(..) => 0.0,
                },
                _ => 0.0,
            };
            let mut glyphs = 0..0;
            if s.kind == Kind::SoftHyphen {
                let l = &looks.list[usize::from(look)];
                let face = looks.fonts.face(l.face);
                if let Some(id) = face.glyph('-') {
                    glyphs = out.glyphs.len() as u32..out.glyphs.len() as u32 + 1;
                    out.glyphs.push(Glyph { id, x: 0.0, y: 0.0 });
                    let units = face.font.glyph_metrics().h_advance(id.into());
                    width = units * l.size / face.upem * l.format.scale;
                }
            }
            out.clusters.push(Cluster {
                at: s.at,
                len: 1,
                look,
                kind: s.kind,
                width,
                glyphs,
                breaks: breaks[i],
                stretch: false,
                level: levels[i],
            });
            i += 1;
            continue;
        }
        let mut end = i + 1;
        while end < d.shown.len()
            && matches!(d.shown[end].kind, Kind::Text | Kind::Space)
            && chosen[end].0 == look
            && chosen[end].2 == script
            && levels[end] == levels[i]
            // The label must not melt into the text.
            && (end != label_len)
        {
            end += 1;
        }
        let l = &looks.list[usize::from(look)];
        let run =
            Piece { shown: &d.shown, chosen: &chosen, breaks: &breaks, at: i..end, label: label_len, level: levels[i] };
        shape_run(&run, l, looks.fonts, look, script, &mut buffer, &mut out);
        i = end;
    }
    if d.shown.len() == label_len {
        out.label = out.clusters.len();
    }
    for c in &mut out.clusters[..out.label] {
        c.len = 0;
    }
    if let Some(label) = a.label {
        // NU-19: without the tab or the space after it.
        let own = &out.clusters[..out.label - usize::from(label.suffix != Suffix::Nothing).min(out.label)];
        let part = match &*label.align {
            "right" => 1.0,
            "center" => 0.5,
            _ => 0.0,
        };
        out.back = own.iter().map(|c| c.width).sum::<f32>() * part;
    }
    // Text put in for a field stands for one character: its first cluster takes it.
    for i in (1..out.clusters.len()).rev() {
        if i > out.label && out.clusters[i].at == out.clusters[i - 1].at {
            out.clusters[i].len = 0;
        }
    }
    out.objects = d.objects;
    out.leaders = leaders(&out, format, &mut looks);
    out.looks = looks.list;
    Some(out)
}

/// Finds the font for each word of a right-to-left script.
struct Words<'a> {
    d: &'a Display,
    script: Option<RtlScript>,
    /// The end of the word looked at last, and the face it got.
    end: usize,
    face: Option<FaceId>,
    /// The faces to try, for this format and script.
    tried: Option<(u16, RtlScript, Arc<[FaceId]>)>,
}

impl<'a> Words<'a> {
    fn new(d: &'a Display) -> Self {
        // What stands in front of the first word goes with it.
        let script = d.shown.iter().find_map(|s| RtlScript::of(s.c));
        Words { d, script, end: 0, face: None, tried: None }
    }

    /// The face for the character at `i`, if it stands in text that runs from right to left. To be asked for one after
    /// the other.
    fn face(&mut self, i: usize, fonts: &mut Fonts) -> Option<FaceId> {
        let shown = &self.d.shown;
        if i < self.end {
            return self.face;
        }
        let first = shown[i];
        let f = &self.d.formats[usize::from(first.format)];
        let own = RtlScript::of(first.c);
        if !matches!(first.kind, Kind::Text | Kind::Space) || (own.is_none() && !f.rtl) {
            return None;
        }
        self.script = own.or(self.script);
        let script = self.script?;
        // A word goes on in another colour.
        let alike = |s: &Shown| {
            let g = &self.d.formats[usize::from(s.format)];
            s.format == first.format
                || (g.ascii == f.ascii && (g.bold, g.italic) == (f.bold, f.italic) && g.size == f.size)
        };
        let digits = first.c == END_OF_VERSE;
        let more = |s: &&Shown| {
            let on = if digits { is_digit(s.c) } else { goes_on(s.c, own) };
            s.kind == Kind::Text && s.small == first.small && on && alike(s)
        };
        let word = own.is_some() && !is_sign(first.c);
        self.end = i + 1 + if word { shown[i + 1..].iter().take_while(more).count() } else { 0 };
        let tried = self.tried.take().filter(|t| (t.0, t.1) == (first.format, script));
        let (.., faces) = self.tried.insert(
            tried.unwrap_or_else(|| (first.format, script, fonts.for_words(&f.ascii, script, f.bold, f.italic))),
        );
        // Letters of two fonts do not join, so one of them has to have all of the word (RL-01).
        let word = || shown[i..self.end].iter().map(|s| s.c).filter(|c| !is_ignorable(*c));
        self.face = faces.iter().copied().find(|id| word().all(|c| fonts.face(*id).has(c)));
        self.face
    }
}

/// The sign for the end of a verse, which fonts draw around the digits that follow it.
const END_OF_VERSE: char = '\u{6DD}';

/// The digits of Arabic, and those of Persian and Urdu.
fn is_digit(c: char) -> bool {
    matches!(c, '\u{660}'..='\u{669}' | '\u{6F0}'..='\u{6F9}')
}

/// Whether a character of these scripts stands by itself, such as a comma or a bracket, so that nothing joins it.
fn is_sign(c: char) -> bool {
    RtlScript::of(c).is_some() && matches!(bidi_class(c), BidiClass::ON | BidiClass::CS | BidiClass::ET)
}

/// Whether a character belongs to a word of this script: its letters, their marks, and what joins them or keeps them
/// apart.
fn goes_on(c: char, script: Option<RtlScript>) -> bool {
    if is_sign(c) || c == END_OF_VERSE {
        return false;
    }
    // The signs for vowels and the line that makes a word longer are used with more than one of them.
    let shared = matches!(c, '\u{640}' | '\u{64B}'..='\u{655}' | '\u{670}');
    shared || RtlScript::of(c) == script || matches!(c, '\u{300}'..='\u{36F}' | '\u{200C}' | '\u{200D}')
}

/// The signs that may stand in front of the stops of a paragraph, in the look of each of its tabs.
fn leaders(s: &Shaped, format: &ParaFormat, looks: &mut Looks) -> Vec<Leader> {
    let mut out: Vec<Leader> = Vec::new();
    for c in &s.clusters {
        let own = match c.kind {
            Kind::Object(n) => match s.objects[usize::from(n)] {
                Object::Align(_, sign) => sign,
                _ => None,
            },
            _ => None,
        };
        let all = format.stops().filter(|_| c.kind == Kind::Tab).filter_map(|t| t.leader);
        for sign in all.chain(own) {
            if out.iter().any(|l| l.sign == sign && l.tab == c.look) {
                continue;
            }
            let tab = &looks.list[usize::from(c.look)];
            let (bold, italic) = (tab.format.bold, tab.format.italic);
            let look = match looks.fonts.face(tab.face).has(sign) {
                true => c.look,
                false => looks.fonts.fallback(sign, bold, italic).map_or(c.look, |f| looks.with(c.look, f)),
            };
            let l = &looks.list[usize::from(look)];
            let face = looks.fonts.face(l.face);
            let Some(glyph) = face.glyph(sign) else { continue };
            let width = face.font.glyph_metrics().h_advance(glyph.into()) * l.size / face.upem * l.format.scale;
            out.push(Leader { sign, tab: c.look, look, glyph, width });
        }
    }
    out
}

/// The text that is shown for objects, and for a page number that was kept as it was elsewhere.
fn stands(p: &Para, d: &Display, label: usize) -> Vec<(u32, String)> {
    let mut out: Vec<(u32, String)> = Vec::new();
    if !p.text.contains(OBJECT) {
        return out;
    }
    let chars: Vec<char> = p.text.chars().collect();
    let text = d.shown[label..].iter().filter(|s| matches!(s.kind, Kind::Text | Kind::Space));
    let other = |at: u32| chars.get(at as usize) == Some(&OBJECT) || d.replaced.contains(&at);
    for s in text.filter(|s| other(s.at)) {
        // A hyphen that holds words together is read like any other.
        let c = if s.c == '\u{2011}' { '-' } else { s.c };
        match out.last_mut() {
            Some((at, text)) if *at == s.at => text.push(c),
            _ => out.push((s.at, c.into())),
        }
    }
    out
}

/// Whether the letters of a script take other shapes next to each other.
fn joins(s: Script) -> bool {
    matches!(s, Script::Arabic | Script::Syriac)
}

fn is_ignorable(c: char) -> bool {
    matches!(c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFE00..=0xFE0F | 0xFEFF) || c.is_control()
}

/// A stretch of a paragraph with one look, script and direction.
struct Piece<'a> {
    shown: &'a [Shown],
    chosen: &'a [(u16, char, Script)],
    breaks: &'a [bool],
    at: Range<usize>,
    /// Where the text begins, after its label.
    label: usize,
    level: u8,
}

impl Piece<'_> {
    /// The letters next to the stretch, which can matter for how it joins (RL-04). Those of the label are not part of
    /// the text, and across a tab, the end of a line or a picture nothing joins.
    fn context(&self, buffer: &mut Buffer) {
        let text = |i: &usize| matches!(self.shown[*i].kind, Kind::Text | Kind::Space);
        let first = if self.at.start < self.label { 0 } else { self.label };
        let last = if self.at.start < self.label { self.label } else { self.shown.len() };
        // Both begin with the nearest, and the library looks at no more than five.
        let near = |all: &mut dyn Iterator<Item = usize>| -> Vec<u32> {
            all.take_while(text).take(5).map(|i| self.chosen[i].1 as u32).collect()
        };
        buffer.set_pre_context_codepoints(&near(&mut (first..self.at.start).rev()));
        buffer.set_post_context_codepoints(&near(&mut (self.at.end..last)));
    }
}

fn shape_run(run: &Piece, l: &Look, fonts: &Fonts, look: u16, script: Script, buffer: &mut Buffer, out: &mut Shaped) {
    let face = fonts.face(l.face);
    let rtl = run.level % 2 == 1;
    buffer.clear();
    for i in run.at.clone() {
        buffer.push(run.chosen[i].1 as u32, i as u32);
    }
    // Digits and signs between the letters go by the same script, but do not join.
    let joined = joins(script) && run.at.clone().any(|i| joins(run.chosen[i].1.script()));
    if joined {
        run.context(buffer);
    }
    buffer.set_direction(if rtl { Direction::RightToLeft } else { Direction::LeftToRight });
    buffer.set_script(harfrust::Script::from_iso15924_tag(Tag::from_be_bytes(script.as_iso15924_tag().to_be_bytes())));
    buffer.set_language(l.format.lang.parse().ok());
    let f = &l.format;
    let off = |t: &[u8; 4]| Feature::new(Tag::new(t), 0, ..);
    // Word leaves kerning and ligatures off unless the document asks for them (KE-01, KE-03).
    let mut features = Vec::with_capacity(4);
    // RL-05: letters that join are always moved by it.
    if !f.kerning && !joined {
        features.push(off(b"kern"));
    }
    if (!f.ligatures || f.spacing != 0.0) && !is_complex(script) {
        features.extend([off(b"liga"), off(b"clig"), off(b"calt")]);
    }
    let font = ShaperFont::new(&face.font);
    if harfrust::shape(&font, buffer, ShapeOptions::new().features(&features)).is_err() {
        return;
    }
    let (infos, places) = (buffer.glyph_infos(), buffer.glyph_positions());
    let scale = l.size / face.upem;
    // Glyphs come in the order they are drawn. Clusters are wanted in the order they are read.
    let mut groups: Vec<Range<usize>> = Vec::with_capacity(infos.len());
    let mut g = 0;
    while g < infos.len() {
        let mut e = g + 1;
        while e < infos.len() && infos[e].cluster == infos[g].cluster {
            e += 1;
        }
        groups.push(g..e);
        g = e;
    }
    if rtl {
        groups.reverse();
    }
    for (n, g) in groups.iter().enumerate() {
        let from = infos[g.start].cluster as usize;
        let to = groups.get(n + 1).map_or(run.at.end, |g| infos[g.start].cluster as usize).max(from + 1);
        let first = out.glyphs.len() as u32;
        let mut x = 0.0;
        for i in g.clone() {
            let p = &places[i];
            out.glyphs.push(Glyph {
                id: infos[i].glyph_id,
                x: (x + p.x_offset as f32 * scale) * f.scale,
                y: p.y_offset as f32 * scale,
            });
            x += p.x_advance as f32 * scale;
        }
        let s = &run.shown[from];
        let count = run.shown[to - 1].at - s.at + 1;
        out.clusters.push(Cluster {
            at: s.at,
            len: count.min(u32::from(u16::MAX)) as u16,
            look,
            kind: s.kind,
            width: x * f.scale + f.spacing * (to - from) as f32,
            glyphs: first..out.glyphs.len() as u32,
            breaks: run.breaks[to - 1],
            stretch: s.kind == Kind::Space || is_ideograph(s.c),
            level: run.level,
        });
    }
}

/// Where lines may end: after which shown characters. The Unicode rules, changed where Word is
/// known to differ (LB-01 to LB-09).
fn break_places(shown: &[Shown], text: &str, mode: u32) -> Vec<bool> {
    let mut out = vec![false; shown.len()];
    if shown.is_empty() {
        return out;
    }
    let mut starts = Vec::with_capacity(shown.len());
    text.char_indices().for_each(|(b, _)| starts.push(b));
    let mut i = 0;
    for (byte, _) in unicode_linebreak::linebreaks(text) {
        while i < starts.len() && starts[i] < byte {
            i += 1;
        }
        out[i - 1] = true;
    }
    let closes = |c: char| matches!(c, ')' | ']' | '}' | '»' | '”' | '’' | '!' | '?' | '.' | ',' | ';' | ':' | '%');
    for i in 0..shown.len() {
        let (c, next) = (shown[i].c, shown.get(i + 1).map(|s| s.c));
        let Some(next) = next else { break };
        let before = i.checked_sub(1).map(|p| shown[p].c);
        match c {
            _ if shown[i].kind == Kind::Space || shown[i].kind == Kind::Tab => out[i] = next != ' ' || closes(next),
            _ if matches!(shown[i].kind, Kind::Break(_)) => out[i] = true,
            // A run of spaces belongs to the word before it.
            _ if next == ' ' => out[i] = false,
            '/' | '|' if !is_ideograph(next) => out[i] = false,
            '-' | '\u{2010}' => {
                out[i] = before.is_some_and(|b| b != ' ' && b != '-') && next != '-' && !closes(next);
            }
            _ if matches!(next, '(' | '[' | '{') && !is_ideograph(c) => out[i] = false,
            _ if mode < 14 && (is_ideograph(c) || is_ideograph(next)) => out[i] = false,
            _ => {}
        }
    }
    *out.last_mut().expect("not empty") = false;
    out
}

/// How deep each character is in text that runs the other way: even from left to right, and odd from right to left.
fn levels(d: &Display, text: &str, bidi: bool) -> Vec<u8> {
    let turned = d.formats.iter().any(|f| f.rtl);
    let plain = !bidi && !turned && text.chars().all(|c| !matches!(c as u32, 0x590..=0x8FF | 0x200F | 0x202B | 0x202E | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF));
    if plain {
        return vec![0; d.shown.len()];
    }
    let mut line: Vec<char> = text.chars().collect();
    if turned {
        turn_signs(&mut line, |i| d.formats[usize::from(d.shown[i].format)].rtl);
    }
    depths(&line, bidi)
}

/// RL-07: puts a mark that runs from right to left in the place of each sign and space that is in such a run, so that
/// it goes the same way. Numbers keep what belongs to them.
fn turn_signs(line: &mut [char], rtl: impl Fn(usize) -> bool) {
    use BidiClass::{AL, AN, CS, EN, ES, ET, L, ON, R, WS};
    let class: Vec<BidiClass> = line.iter().map(|c| bidi_class(*c)).collect();
    // The last letter so far, which numbers go by.
    let mut last = L;
    // Where the signs such as % end that stand side by side here, and whether a number is next to them.
    let mut signs = (0, false);
    for (i, own) in class.iter().copied().enumerate() {
        if matches!(own, L | R | AL) {
            last = own;
        }
        if own == ET && i >= signs.0 {
            let end = i + class[i..].iter().take_while(|c| **c == ET).count();
            signs = (end, class.get(end) == Some(&EN) || (i > 0 && class[i - 1] == EN));
        }
        let beside = || Some((*class.get(i.checked_sub(1)?)?, *class.get(i + 1)?));
        let of_number = match own {
            ES => last != AL && beside() == Some((EN, EN)),
            CS => matches!(beside(), Some((EN, EN) | (AN, AN))),
            ET => last != AL && signs.1,
            WS | ON => false,
            _ => true,
        };
        if !of_number && rtl(i) {
            line[i] = if last == AL { '\u{61C}' } else { '\u{200F}' };
        }
    }
}
