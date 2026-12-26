//! What text, paragraphs and tables look like once styles, lists, tables and direct formatting are
//! put together the way Word does it.
//!
//! Rule numbers such as ST-05 refer to `docs/riset/03-aturan-tata-letak-word.md`.
use crate::{
    direction::theme_script,
    document::Snapshot,
    model::{Block, Group, GroupKind, IdMap, NodeId, Para, Props, Story, key_of},
    numbering::{Counters, Label, Numbering},
    table::{Parts, SampleCell},
    theme::Theme,
    xml::{El, Node},
};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn hex(s: &str) -> Option<Rgb> {
        let n =
            u32::from_str_radix(s.trim_start_matches('#'), 16).ok().filter(|_| s.trim_start_matches('#').len() == 6)?;
        Some(Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
    }
    /// Red, green and blue from 0 to 1.
    pub fn parts(self) -> [f32; 3] {
        [self.0, self.1, self.2].map(|v| f32::from(v) / 255.0)
    }
    pub fn of(parts: [f32; 3]) -> Rgb {
        let [r, g, b] = parts.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
        Rgb(r, g, b)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LineStyle {
    #[default]
    Single,
    Double,
    Dotted,
    Dashed,
    DotDash,
    Wave,
    Triple,
    /// A thick line between two thin ones.
    ThinThickThin(Gap),
    /// A thick line and a thin one, seen from the top or from the left.
    ThickThin(Gap),
    /// The same the other way round.
    ThinThick(Gap),
}

/// How far two lines that belong together are apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    Small,
    Medium,
    Large,
}

/// A border on one side of a paragraph, cell or table. Sizes are in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub style: LineStyle,
    pub width: f32,
    /// Distance from the text.
    pub space: f32,
    /// `None` means black or white, whichever can be read.
    pub color: Option<Rgb>,
}

impl Border {
    /// The lines that it is made of, from the top or from the left: where each begins and how thick it is, in parts of
    /// the width (TL-27, TL-30).
    pub fn bars(&self) -> Vec<(f32, f32)> {
        // A thick line, the gap and a thin line. Some of them are as wide whatever the file says.
        let fixed = |points: f32| points / self.width;
        let three = |gap| match gap {
            Gap::Small => (1.0, fixed(0.75), fixed(0.75)),
            Gap::Medium => (1.0, 0.5, 0.5),
            Gap::Large => (fixed(1.5), 1.0, fixed(0.75)),
        };
        match self.style {
            // Taken to be as those of two lines are.
            LineStyle::ThinThickThin(gap) => {
                let (thick, gap, thin) = three(gap);
                vec![(0.0, thin), (thin + gap, thick), (thin + thick + 2.0 * gap, thin)]
            }
            LineStyle::Double => vec![(0.0, 1.0), (2.0, 1.0)],
            LineStyle::Triple => vec![(0.0, 1.0), (2.0, 1.0), (4.0, 1.0)],
            LineStyle::ThickThin(gap) => {
                let (thick, gap, thin) = three(gap);
                vec![(0.0, thick), (thick + gap, thin)]
            }
            LineStyle::ThinThick(gap) => {
                let (thick, gap, thin) = three(gap);
                vec![(0.0, thin), (thin + gap, thick)]
            }
            _ => vec![(0.0, 1.0)],
        }
    }
    /// Whether it is made of more than one line.
    pub fn is_compound(&self) -> bool {
        use LineStyle::{Double, ThickThin, ThinThick, ThinThickThin, Triple};
        matches!(self.style, Double | Triple | ThickThin(_) | ThinThick(_) | ThinThickThin(_))
    }
    /// How thick it is altogether.
    pub fn thickness(&self) -> f32 {
        let last = if self.is_compound() { self.bars().pop() } else { None };
        self.width * last.map_or(1.0, |(from, thick)| from + thick)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Edges<T> {
    pub top: T,
    pub left: T,
    pub bottom: T,
    pub right: T,
}

impl<T> Edges<T> {
    /// With left and right the other way around in what runs from right to left.
    pub fn turned(self, bidi: bool) -> Self {
        if bidi { Edges { left: self.right, right: self.left, ..self } } else { self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Baseline {
    #[default]
    Normal,
    Super,
    Sub,
}

/// Fully resolved character formatting. Sizes are in points.
#[derive(Clone, Debug, PartialEq)]
pub struct CharFormat {
    /// Fonts for basic Latin, other European, East Asian and right-to-left text. In a run that says it is of the last
    /// kind, all of them are the font for that.
    pub ascii: Arc<str>,
    pub hansi: Arc<str>,
    pub east: Arc<str>,
    pub complex: Arc<str>,
    /// Files have the size, the weight, the slant and the language twice, once more for right-to-left text. Those are
    /// here that go with what the run says it is, whatever its letters are (RL-08).
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub caps: bool,
    pub small_caps: bool,
    pub strike: bool,
    pub double_strike: bool,
    pub underline: Option<(LineStyle, bool)>,
    /// Underline without lines below spaces.
    pub underline_words: bool,
    pub underline_color: Option<Rgb>,
    pub color: Option<Rgb>,
    pub highlight: Option<Rgb>,
    pub shade: Option<Rgb>,
    pub border: Option<Border>,
    pub baseline: Baseline,
    pub raise: f32,
    pub spacing: f32,
    /// Horizontal stretch, 1.0 is normal.
    pub scale: f32,
    pub kerning: bool,
    /// The size from which on it is meant to be there.
    pub kern_from: Option<f32>,
    pub ligatures: bool,
    pub hidden: bool,
    /// Runs from right to left, with all that has no direction of its own.
    pub rtl: bool,
    pub lang: Arc<str>,
    /// The character style, by id.
    pub style: Option<Arc<str>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
    /// Justified including the last line.
    Distribute,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight {
    /// Times the natural height of the font.
    Multiple(f32),
    Exact(f32),
    AtLeast(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabAlign {
    Left,
    Center,
    Right,
    Decimal,
    Bar,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tab {
    /// Distance from the text margin.
    pub at: f32,
    pub align: TabAlign,
    /// The character that fills the space, if any.
    pub leader: Option<char>,
}

impl ParaFormat {
    /// The places that a tab can go to.
    pub fn stops(&self) -> impl Iterator<Item = &Tab> {
        self.tabs.iter().filter(|t| t.align != TabAlign::Bar)
    }
}

/// The characters that can fill the space before a tab stop, by their names in files.
const LEADERS: [(char, &str); 4] = [('.', "dot"), ('-', "hyphen"), ('_', "underscore"), ('·', "middleDot")];

pub(crate) fn leader_name(c: char) -> Option<&'static str> {
    LEADERS.iter().find(|l| l.0 == c).map(|l| l.1)
}

/// Fully resolved paragraph formatting. Sizes are in points.
#[derive(Clone, Debug, PartialEq)]
pub struct ParaFormat {
    /// The paragraph style, by id.
    pub style: Arc<str>,
    pub align: Align,
    pub left: f32,
    pub right: f32,
    /// First line indent; negative when it hangs.
    pub first: f32,
    pub before: f32,
    pub after: f32,
    pub before_auto: bool,
    pub after_auto: bool,
    pub contextual: bool,
    pub line: LineHeight,
    pub keep_next: bool,
    pub keep_lines: bool,
    pub page_break_before: bool,
    pub widow_control: bool,
    pub borders: Edges<Option<Border>>,
    pub between: Option<Border>,
    pub shade: Option<Rgb>,
    pub tabs: Vec<Tab>,
    /// The list this belongs to: number id and level.
    pub list: Option<(i32, usize)>,
    /// 0 for a top level heading.
    pub outline: Option<usize>,
    pub bidi: bool,
    pub snap_to_grid: bool,
    pub hyphenate: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Width {
    #[default]
    Auto,
    Points(f32),
    /// Part of the space available, 1.0 is all of it.
    Part(f32),
}

/// Where a floating table sits.
#[derive(Clone, Debug, PartialEq)]
pub struct TableFloat {
    pub x: f32,
    pub y: f32,
    /// `left`, `center`, `right`, `inside` or `outside` instead of `x`.
    pub align_x: Option<String>,
    pub align_y: Option<String>,
    /// `margin`, `page` or `text`.
    pub anchor_x: String,
    pub anchor_y: String,
    pub margins: Edges<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableFormat {
    pub width: Width,
    pub fixed: bool,
    pub indent: f32,
    pub align: Align,
    pub borders: Edges<Option<Border>>,
    pub inside_h: Option<Border>,
    pub inside_v: Option<Border>,
    pub margins: Edges<f32>,
    pub cell_spacing: f32,
    pub float: Option<TableFloat>,
    /// Columns run from right to left.
    pub bidi: bool,
    /// Column widths from the file.
    pub grid: Vec<f32>,
}

impl TableFormat {
    /// The lines around a cell: its own, or else those of the table, which are others where the cell has
    /// no neighbour.
    pub fn lines(&self, cell: &CellFormat, outer: Edges<bool>) -> Edges<Option<Border>> {
        let pick = |own: Option<Option<Border>>, outer: bool, edge: Option<Border>, inside: Option<Border>| {
            own.unwrap_or(if outer { edge } else { inside })
        };
        let (own, edge) = (&cell.borders, &self.borders);
        Edges {
            top: pick(own.top, outer.top, edge.top, self.inside_h),
            bottom: pick(own.bottom, outer.bottom, edge.bottom, self.inside_h),
            left: pick(own.left, outer.left, edge.left, self.inside_v),
            right: pick(own.right, outer.right, edge.right, self.inside_v),
        }
    }
}

/// Whether the style of a table gives lines or colours to some of its cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StyleMarks {
    pub lines: bool,
    pub shades: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowHeight {
    Auto,
    AtLeast(f32),
    Exact(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct RowFormat {
    pub height: RowHeight,
    pub cant_split: bool,
    pub header: bool,
    pub grid_before: usize,
    pub grid_after: usize,
    /// The space around its cells, when that is not the one of the whole table.
    pub cell_spacing: Option<f32>,
    pub deleted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum VAlign {
    #[default]
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Merge {
    #[default]
    None,
    Start,
    Continue,
}

impl Merge {
    /// What `vMerge` says about a cell.
    pub(crate) fn of(mark: Option<&El>) -> Merge {
        match mark {
            None => Merge::None,
            Some(e) if e.val() == Some("restart") => Merge::Start,
            Some(_) => Merge::Continue,
        }
    }
}

/// How many columns a cell covers with this `gridSpan`. More than a thousand are a mistake in the file,
/// or worse.
pub(crate) fn span(mark: Option<&El>) -> usize {
    mark.and_then(|e| e.val()?.parse().ok()).unwrap_or(1).clamp(1, 1000)
}

#[derive(Clone, Debug, PartialEq)]
pub struct CellFormat {
    pub width: Width,
    pub span: usize,
    pub merge: Merge,
    /// `Some(None)` removes a border; `None` leaves it to the table.
    pub borders: Edges<Option<Option<Border>>>,
    pub shade: Option<Rgb>,
    pub margins: Edges<f32>,
    pub valign: VAlign,
    pub no_wrap: bool,
    /// Whether the last paragraph makes the cell higher only when there is something in it.
    pub hides_mark: bool,
    pub vertical_text: bool,
    /// What the table style adds to the text in this cell.
    pub text: Arc<CellText>,
}

/// Formatting that a table style gives to the text of a cell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellText {
    ppr: Map,
    rpr: Map,
}

type Map = BTreeMap<String, El>;

#[derive(Clone, Debug, Default, PartialEq)]
struct Style {
    ppr: Map,
    rpr: Map,
    tblpr: Map,
    trpr: Map,
    tcpr: Map,
    /// Conditional parts of a table style, by type.
    parts: HashMap<String, Style>,
    /// The style in this chain that sets the list, and whether an indent is set at or below it.
    list_indent: bool,
}

/// What a style is called and how the gallery should treat it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleInfo {
    pub id: Arc<str>,
    pub name: String,
    pub kind: StyleKind,
    pub next: Option<Arc<str>>,
    pub based_on: Option<Arc<str>>,
    /// The character style that goes with a paragraph style, for a part of a paragraph.
    pub link: Option<Arc<str>>,
    pub quick: bool,
    pub hidden: bool,
    pub priority: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StyleKind {
    Paragraph,
    Character,
    Table,
    Numbering,
}

/// All definitions of a document, ready to be asked what something looks like.
#[derive(Debug)]
pub struct Formats {
    defaults: Style,
    styles: HashMap<Arc<str>, Style>,
    pub list: Vec<StyleInfo>,
    default_para: Arc<str>,
    default_table: Option<Arc<str>>,
    pub numbering: Numbering,
    theme: Arc<Theme>,
    /// The letters that the fonts of the theme for complex text are for.
    complex_script: &'static str,
    /// Word's compatibility mode. 15 is current; lower means an older layout.
    pub mode: u32,
    pub default_tab: f32,
    pub even_odd: bool,
    /// Left and right margins change places on even pages.
    pub mirrored: bool,
    /// The room for the binding is above the text and not beside it.
    pub gutter_at_top: bool,
    /// Whether lines around a page that are measured from the text go around its header and its footer.
    pub framed_margins: (bool, bool),
    pub auto_hyphenate: bool,
    /// Whether text in tables stands on the lines of the grid too.
    pub grid_in_tables: bool,
}

/// The definitions that are not what they were, by the names that text refers to them with.
#[derive(Debug, Default)]
pub struct Changed {
    styles: Vec<Arc<str>>,
    lists: Vec<i32>,
}

impl Changed {
    /// Whether a paragraph may look different. It is said of too many rather than of too few.
    pub fn in_para(&self, p: &Para) -> bool {
        let props = |p: &Props| p.iter().any(|(k, v)| self.said(k, v));
        props(&p.props) || p.runs.iter().any(|r| props(&r.props) || r.obj.as_ref().is_some_and(|o| self.in_xml(&o.xml)))
    }

    pub fn in_block(&self, b: &Block) -> bool {
        match b {
            Block::Para(p) => self.in_para(p),
            Block::Group(g) => self.in_group(g),
            Block::Raw(r) => self.in_xml(&r.xml),
            Block::Section(_) => false,
        }
    }

    pub fn in_group(&self, g: &Group) -> bool {
        g.props.iter().any(|(k, v)| self.said(k, v)) || g.kids.iter().any(|k| self.in_block(k))
    }

    fn said(&self, key: &str, xml: &str) -> bool {
        matches!(key, "pStyle" | "rStyle" | "tblStyle" | "rPr" | "numPr") && self.in_xml(xml)
    }

    /// A drawing can have text of its own.
    fn in_xml(&self, xml: &str) -> bool {
        self.styles.iter().any(|s| xml.contains(&**s)) || !self.lists.is_empty() && xml.contains("numId")
    }

    pub fn is_empty(&self) -> bool {
        self.styles.is_empty() && self.lists.is_empty()
    }
}

const TOGGLES: [&str; 13] = [
    "b",
    "bCs",
    "i",
    "iCs",
    "caps",
    "smallCaps",
    "strike",
    "dstrike",
    "outline",
    "shadow",
    "emboss",
    "imprint",
    "vanish",
];

/// Reads a length in twips, or with a unit as some files have it, into points.
pub fn twips(s: &str) -> Option<f32> {
    // Strict files may write "1in" or "12pt" instead of twips.
    let units = [("pt", 1.0), ("in", 72.0), ("cm", 72.0 / 2.54), ("mm", 72.0 / 25.4), ("pc", 12.0), ("pi", 12.0)];
    if let Some((u, f)) = units.iter().find(|(u, _)| s.ends_with(u)) {
        return s[..s.len() - u.len()].trim().parse::<f32>().ok().map(|n| n * f);
    }
    s.trim().parse::<f32>().ok().map(|n| n / 20.0)
}

/// Whether text takes its look from the settings for right-to-left text: what is said twice in files (RL-08).
pub(crate) fn is_twin(m: &BTreeMap<String, El>) -> bool {
    ["rtl", "cs"].iter().any(|k| on(m.get(*k)) == Some(true))
}

/// Where a file says which language letters are in.
pub(crate) fn lang_key(m: &BTreeMap<String, El>) -> &'static str {
    if is_twin(m) { "w:bidi" } else { "w:val" }
}

pub(crate) fn language(m: &BTreeMap<String, El>) -> Option<&str> {
    m.get("lang")?.attr(lang_key(m)).filter(|l| !l.is_empty())
}

pub(crate) fn on(e: Option<&El>) -> Option<bool> {
    e.map(|e| e.val().is_none_or(told))
}

/// Whether a value of a setting that is on or off says that it is on.
pub(crate) fn told(value: &str) -> bool {
    !matches!(value, "0" | "false" | "off" | "none")
}

fn tw(e: &El, attr: &str) -> Option<f32> {
    e.attr(attr).and_then(twips)
}

impl Snapshot {
    /// Whether something is turned on in the settings of the document.
    pub(crate) fn has_setting(&self, name: &str) -> bool {
        on(self.settings.get(name).as_ref()).unwrap_or(false)
    }

    /// Whether the room for the binding is above the text and not beside it.
    pub(crate) fn gutter_at_top(&self) -> bool {
        self.has_setting("gutterAtTop") && !self.has_setting("mirrorMargins")
    }
}

/// Lays one property over another. Some elements hold several settings that combine one by one.
fn merge(into: &mut Map, key: &str, new: &El) {
    let Some(old) = into.get_mut(key) else {
        into.insert(key.into(), new.clone());
        return;
    };
    match key {
        "rFonts" | "lang" | "spacing" | "ind" => {
            for (k, v) in &new.attrs {
                // A theme font and a named font set the same thing; the later one wins.
                match k.as_str() {
                    "w:ascii" => old.unset("w:asciiTheme"),
                    "w:hAnsi" => old.unset("w:hAnsiTheme"),
                    "w:eastAsia" => old.unset("w:eastAsiaTheme"),
                    "w:cs" => old.unset("w:cstheme"),
                    // One value under two names (ST-04).
                    "w:firstLine" => old.unset("w:hanging"),
                    "w:hanging" => old.unset("w:firstLine"),
                    "w:start" => old.unset("w:left"),
                    "w:left" => old.unset("w:start"),
                    "w:end" => old.unset("w:right"),
                    "w:right" => old.unset("w:end"),
                    _ => {}
                }
                old.set(k, v);
            }
        }
        "pBdr" | "tblBorders" | "tcBorders" | "tblCellMar" | "tcMar" | "numPr" => {
            for k in new.els() {
                old.kids.retain(|n| !matches!(n, Node::El(o) if o.name == k.name));
                old.kids.push(Node::El(k.clone()));
            }
        }
        // Tab stops add up; the same position is replaced (TB-02).
        "tabs" => {
            for k in new.els() {
                old.kids.retain(|n| !matches!(n, Node::El(o) if o.attr("w:pos") == k.attr("w:pos")));
                old.kids.push(Node::El(k.clone()));
            }
        }
        _ => *old = new.clone(),
    }
}

fn lay(into: &mut Map, over: &Map) {
    for (k, e) in over {
        merge(into, k, e);
    }
}

/// One set of properties laid over another.
pub(crate) fn over(base: &Props, more: &Props) -> Props {
    let mut m = direct(base);
    lay(&mut m, &direct(more));
    m.into_iter().map(|(k, e)| (k, e.to_string())).collect()
}

/// What `tblCellSpacing` says in points.
fn spacing(e: Option<&El>) -> f32 {
    match width(e) {
        Width::Points(p) => p.max(0.0),
        _ => 0.0,
    }
}

fn read(e: Option<&El>) -> Map {
    let mut m = Map::new();
    for k in e.into_iter().flat_map(El::els) {
        merge(&mut m, &key_of(&k.name), k);
    }
    m
}

fn direct(p: &Props) -> Map {
    p.iter().filter_map(|(k, _)| Some((k.to_string(), p.el(k)?))).collect()
}

impl Style {
    fn read(e: &El) -> Style {
        Style {
            ppr: read(e.get("w:pPr")),
            rpr: read(e.get("w:rPr")),
            tblpr: read(e.get("w:tblPr")),
            trpr: read(e.get("w:trPr")),
            tcpr: read(e.get("w:tcPr")),
            parts: e
                .els()
                .filter(|k| k.name == "w:tblStylePr")
                .filter_map(|k| Some((k.attr("w:type")?.to_string(), Style::read(k))))
                .collect(),
            list_indent: false,
        }
    }
    fn lay(&mut self, over: &Style) {
        // An indent in the style that sets the list, or in one based on it, beats the list's own
        // (ST-03). One further up the chain does not.
        self.list_indent = over.ppr.contains_key("ind") || (self.list_indent && !over.ppr.contains_key("numPr"));
        lay(&mut self.ppr, &over.ppr);
        lay(&mut self.rpr, &over.rpr);
        lay(&mut self.tblpr, &over.tblpr);
        lay(&mut self.trpr, &over.trpr);
        lay(&mut self.tcpr, &over.tcpr);
        for (k, p) in &over.parts {
            self.parts.entry(k.clone()).or_default().lay(p);
        }
    }
}

impl Formats {
    pub fn new(snap: &Snapshot) -> Self {
        let sheet: Vec<El> =
            snap.styles.entries.iter().filter_map(|(_, x)| crate::xml::parse_fragment(x).ok()).collect();
        let raw: HashMap<&str, &El> =
            sheet.iter().filter(|e| e.name == "w:style").filter_map(|e| Some((e.attr("w:styleId")?, e))).collect();
        let mut styles = HashMap::new();
        for id in raw.keys() {
            // From the style up to its root, stopping at a loop.
            let (mut chain, mut at) = (Vec::new(), Some(*id));
            while let Some(e) = at.and_then(|i| raw.get(i)).filter(|_| chain.len() < 64) {
                chain.push(*e);
                at = e.get("w:basedOn").and_then(El::val);
            }
            let mut s = Style::default();
            chain.iter().rev().for_each(|e| s.lay(&Style::read(e)));
            styles.insert(Arc::from(*id), s);
        }
        let list: Vec<StyleInfo> = sheet.iter().filter(|e| e.name == "w:style").filter_map(style_info).collect();
        let default_of = |kind: &str| {
            sheet
                .iter()
                .filter(|e| e.name == "w:style" && e.attr("w:type") == Some(kind))
                .find(|e| matches!(e.attr("w:default"), Some("1" | "true" | "on")))
                .and_then(|e| e.attr("w:styleId"))
                .map(Arc::from)
        };
        let doc = sheet.iter().find(|e| e.name == "w:docDefaults");
        // ST-24: Word has its own when the styles have none, not even empty ones.
        let own = "<w:pPr><w:spacing w:after=\"160\" w:line=\"278\" w:lineRule=\"auto\"/></w:pPr>";
        let is_silent = !sheet.is_empty() && doc.is_none_or(|d| d.get("w:pPrDefault").is_none());
        let own = is_silent.then(|| crate::xml::parse_fragment(own).ok()).flatten();
        let defaults = Style {
            ppr: read(own.as_ref().or_else(|| doc?.path(&["w:pPrDefault", "w:pPr"]))),
            rpr: read(doc.and_then(|d| d.path(&["w:rPrDefault", "w:rPr"]))),
            ..Style::default()
        };
        let compat = snap.settings.get("compat");
        let setting = |name: &str| snap.has_setting(name);
        let mode = compat
            .iter()
            .flat_map(El::els)
            .find(|e| e.name == "w:compatSetting" && e.attr("w:name") == Some("compatibilityMode"))
            .and_then(|e| e.val()?.parse().ok())
            .unwrap_or(12);
        Formats {
            defaults,
            styles,
            list,
            default_para: default_of("paragraph").unwrap_or_else(|| "".into()),
            default_table: default_of("table"),
            numbering: Numbering::new(snap),
            theme: snap.theme.clone(),
            complex_script: theme_script(
                snap.settings.get("themeFontLang").as_ref().and_then(|e| e.attr("w:bidi")).unwrap_or(""),
            ),
            mode,
            default_tab: snap
                .settings
                .get("defaultTabStop")
                .and_then(|e| twips(e.val()?))
                .filter(|t| *t > 0.0)
                .unwrap_or(36.0),
            even_odd: setting("evenAndOddHeaders"),
            mirrored: setting("mirrorMargins"),
            gutter_at_top: snap.gutter_at_top(),
            framed_margins: (!setting("bordersDoNotSurroundHeader"), !setting("bordersDoNotSurroundFooter")),
            auto_hyphenate: setting("autoHyphenation"),
            grid_in_tables: on(compat.as_ref().and_then(|c| c.get("w:adjustLineHeightInTable"))).unwrap_or(false),
        }
    }

    /// What text looks different with than it did with the definitions from before. `None` when that can be
    /// all of it.
    pub fn changed_since(&self, old: &Formats) -> Option<Changed> {
        let names = |f: &Formats| (f.default_para.clone(), f.default_table.clone(), f.complex_script);
        let all = |f: &Formats| (names(f), f.mode, f.default_tab, f.auto_hyphenate);
        if self.defaults != old.defaults || all(self) != all(old) || !Arc::ptr_eq(&self.theme, &old.theme) {
            return None;
        }
        let lists = self.numbering.changed_since(&old.numbering);
        let in_list = |s: &Style| {
            let num = s.ppr.get("numPr").and_then(|e| e.get("w:numId")?.val()?.parse().ok());
            num.is_some_and(|n: i32| lists.contains(&n))
        };
        let differs = |id: &&Arc<str>| {
            let (a, b) = (self.styles.get(*id), old.styles.get(*id));
            a != b || a.is_some_and(in_list)
        };
        let gone = old.styles.keys().filter(|id| !self.styles.contains_key(*id));
        let styles: Vec<_> = self.styles.keys().filter(differs).chain(gone).cloned().collect();
        let everywhere = |id: &Arc<str>| *id == self.default_para || Some(id) == self.default_table.as_ref();
        // An id with a sign that XML writes in another way could not be found in it.
        let odd = |id: &Arc<str>| id.is_empty() || id.contains(['&', '<', '>', '"', '\'']);
        (!styles.iter().any(|id| everywhere(id) || odd(id))).then_some(Changed { styles, lists })
    }

    /// Whether all styles say the same in these parts of what they say about letters.
    pub(crate) fn letters_like(&self, old: &Formats, parts: &[&str]) -> bool {
        // A paragraph whose style is not there has the usual one.
        fn of<'a>(f: &'a Formats, id: &Arc<str>) -> Option<&'a Map> {
            f.styles.get(id).or(f.styles.get(&f.default_para)).map(|s| &s.rpr)
        }
        let alike = |a: &Map, b: &Map| parts.iter().all(|p| a.get(*p) == b.get(*p));
        let same = |id: &Arc<str>| match (of(self, id), of(old, id)) {
            (Some(a), Some(b)) => alike(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        alike(&self.defaults.rpr, &old.defaults.rpr) && self.styles.keys().chain(old.styles.keys()).all(same)
    }

    pub fn info(&self, id: &str) -> Option<&StyleInfo> {
        self.list.iter().find(|s| &*s.id == id)
    }

    /// The paragraph style in use, falling back to the default when the file names a missing one.
    pub fn style_of(&self, props: &Props) -> Arc<str> {
        let named = props.el("pStyle").and_then(|e| Some(Arc::from(e.val()?)));
        named.filter(|id: &Arc<str>| self.styles.contains_key(id)).unwrap_or_else(|| self.default_para.clone())
    }

    pub fn default_style(&self) -> &Arc<str> {
        &self.default_para
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    fn color(&self, e: &El, attr: &str) -> Option<Rgb> {
        let theme = match attr {
            "w:fill" => ("w:themeFill", "w:themeFillTint", "w:themeFillShade"),
            _ => ("w:themeColor", "w:themeTint", "w:themeShade"),
        };
        // Word stores the computed colour next to the theme reference.
        e.attr(attr).and_then(Rgb::hex).or_else(|| self.theme.color(e.attr(theme.0)?, e.attr(theme.1), e.attr(theme.2)))
    }

    fn shade(&self, e: Option<&El>) -> Option<Rgb> {
        let e = e?;
        let back = self.color(e, "w:fill");
        let part = match e.val() {
            Some("solid") => 1.0,
            Some(v) if v.starts_with("pct") => v[3..].parse::<f32>().ok()? / 100.0,
            _ => return back,
        };
        let (front, back) = (self.color(e, "w:color").unwrap_or(Rgb(0, 0, 0)), back.unwrap_or(Rgb(255, 255, 255)));
        let mix = |a: u8, b: u8| (f32::from(a) * part + f32::from(b) * (1.0 - part)).round() as u8;
        Some(Rgb(mix(front.0, back.0), mix(front.1, back.1), mix(front.2, back.2)))
    }

    fn border(&self, e: &El) -> Option<Border> {
        let style = match e.val()? {
            "nil" | "none" => return None,
            "double" => LineStyle::Double,
            "triple" => LineStyle::Triple,
            "thinThickThinSmallGap" => LineStyle::ThinThickThin(Gap::Small),
            "thinThickThinMediumGap" => LineStyle::ThinThickThin(Gap::Medium),
            "thinThickThinLargeGap" => LineStyle::ThinThickThin(Gap::Large),
            // The names go from the bottom to the top.
            "thinThickSmallGap" => LineStyle::ThickThin(Gap::Small),
            "thinThickMediumGap" => LineStyle::ThickThin(Gap::Medium),
            "thinThickLargeGap" => LineStyle::ThickThin(Gap::Large),
            "thickThinSmallGap" => LineStyle::ThinThick(Gap::Small),
            "thickThinMediumGap" => LineStyle::ThinThick(Gap::Medium),
            "thickThinLargeGap" => LineStyle::ThinThick(Gap::Large),
            "dotted" => LineStyle::Dotted,
            "dashed" | "dashSmallGap" => LineStyle::Dashed,
            "dotDash" | "dotDotDash" | "dashDotStroked" => LineStyle::DotDash,
            "wave" | "doubleWave" => LineStyle::Wave,
            _ => LineStyle::Single,
        };
        let number = |a: &str| e.attr(a).and_then(|v| v.parse::<f32>().ok());
        Some(Border {
            style,
            width: number("w:sz").unwrap_or(4.0).clamp(2.0, 96.0) / 8.0,
            space: number("w:space").unwrap_or(0.0),
            color: self.color(e, "w:color"),
        })
    }

    fn edges(&self, e: Option<&El>) -> Edges<Option<Option<Border>>> {
        let side = |names: [&str; 2]| names.iter().find_map(|n| e?.get(n)).map(|b| self.border(b));
        Edges {
            top: side(["w:top", "w:top"]),
            left: side(["w:left", "w:start"]),
            bottom: side(["w:bottom", "w:bottom"]),
            right: side(["w:right", "w:end"]),
        }
    }

    /// The borders around a page, from `w:pgBorders`.
    pub fn page_borders(&self, e: Option<&El>) -> Edges<Option<Border>> {
        let b = self.edges(e);
        Edges { top: b.top.flatten(), left: b.left.flatten(), bottom: b.bottom.flatten(), right: b.right.flatten() }
    }

    /// Paragraph properties before list and direct formatting: defaults, table, style.
    fn para_base(&self, style: &str, cell: Option<&CellText>) -> Map {
        let mut m = self.defaults.ppr.clone();
        if let Some(c) = cell {
            lay(&mut m, &c.ppr);
        }
        if let Some(s) = self.styles.get(style) {
            lay(&mut m, &s.ppr);
        }
        m
    }

    pub fn para(&self, p: &Props, cell: Option<&CellText>) -> ParaFormat {
        self.para_over(&self.style_of(p), cell, p)
    }

    /// Formatting of a paragraph whose properties are laid over this style, whatever they name.
    pub fn para_over(&self, style: &str, cell: Option<&CellText>, p: &Props) -> ParaFormat {
        let mut m = self.para_base(style, cell);
        let own = direct(p);
        // ST-02 and ST-03: the list goes over the style, unless the style that brings the list
        // also sets the indent.
        let list =
            self.numbering.level_of(own.get("numPr"), self.styles.get(style).and_then(|s| s.ppr.get("numPr")), style);
        if let Some((num, level)) = list
            && let Some(l) = self.numbering.level(num, level)
        {
            let by_style = !own.contains_key("numPr") && self.styles.get(style).is_some_and(|s| s.list_indent);
            for (k, e) in l.ppr.els().map(|e| (key_of(&e.name), e)) {
                if (k == "ind" && !by_style) || k == "tabs" {
                    merge(&mut m, &k, e);
                }
            }
        }
        lay(&mut m, &own);

        let (ind, sp) = (m.get("ind"), m.get("spacing"));
        let ind_of = |a: &str, b: &str| ind.and_then(|e| tw(e, a).or_else(|| tw(e, b))).unwrap_or(0.0);
        let sp_of = |a: &str| sp.and_then(|e| tw(e, a));
        let lines =
            |a: &str| sp.and_then(|e| e.attr(a)?.parse::<f32>().ok()).filter(|n| *n != 0.0).map(|n| n / 100.0 * 12.0);
        let auto = |a: &str| sp.and_then(|e| e.attr(a)).is_some_and(|v| matches!(v, "1" | "true" | "on"));
        let bidi = on(m.get("bidi")).unwrap_or(false);
        let align = match m.get("jc").and_then(El::val) {
            Some("center") => Align::Center,
            // In right-to-left paragraphs "left" means the start of the line.
            Some("right") => {
                if bidi {
                    Align::Left
                } else {
                    Align::Right
                }
            }
            Some("left") => {
                if bidi {
                    Align::Right
                } else {
                    Align::Left
                }
            }
            Some("end") => {
                if bidi {
                    Align::Left
                } else {
                    Align::Right
                }
            }
            Some("both" | "lowKashida" | "mediumKashida" | "highKashida") => Align::Justify,
            Some("distribute" | "thaiDistribute") => Align::Distribute,
            _ => {
                if bidi {
                    Align::Right
                } else {
                    Align::Left
                }
            }
        };
        let line = match (sp.and_then(|e| e.attr("w:line")), sp.and_then(|e| e.attr("w:lineRule"))) {
            (Some(l), Some("exact")) => LineHeight::Exact(twips(l).unwrap_or(12.0)),
            (Some(l), Some("atLeast")) => LineHeight::AtLeast(twips(l).unwrap_or(0.0)),
            (Some(l), _) => LineHeight::Multiple(l.parse::<f32>().ok().filter(|n| *n > 0.0).unwrap_or(240.0) / 240.0),
            _ => LineHeight::Multiple(1.0),
        };
        let edge = self.edges(m.get("pBdr"));
        let outline = m.get("outlineLvl").and_then(|e| e.val()?.parse().ok()).filter(|l| *l < 9);
        let heading = self.info(style).and_then(|s| heading_level(&s.name));
        let mut tabs: Vec<Tab> = m.get("tabs").into_iter().flat_map(El::els).filter_map(tab).collect();
        tabs.sort_by(|a, b| a.at.total_cmp(&b.at));
        let get = |k: &str| on(m.get(k));
        ParaFormat {
            align,
            left: ind_of("w:left", "w:start"),
            right: ind_of("w:right", "w:end"),
            first: ind.map_or(0.0, |e| tw(e, "w:firstLine").or_else(|| tw(e, "w:hanging").map(|h| -h)).unwrap_or(0.0)),
            before: lines("w:beforeLines").or_else(|| sp_of("w:before")).unwrap_or(0.0),
            after: lines("w:afterLines").or_else(|| sp_of("w:after")).unwrap_or(0.0),
            before_auto: auto("w:beforeAutospacing"),
            after_auto: auto("w:afterAutospacing"),
            contextual: get("contextualSpacing").unwrap_or(false),
            line,
            keep_next: get("keepNext").unwrap_or(false),
            keep_lines: get("keepLines").unwrap_or(false),
            page_break_before: get("pageBreakBefore").unwrap_or(false),
            widow_control: get("widowControl").unwrap_or(true),
            borders: Edges {
                top: edge.top.flatten(),
                left: edge.left.flatten(),
                bottom: edge.bottom.flatten(),
                right: edge.right.flatten(),
            },
            between: m.get("pBdr").and_then(|b| self.border(b.get("w:between")?)),
            shade: self.shade(m.get("shd")),
            tabs,
            list,
            // Headings keep their level whatever the file says (ST-20).
            outline: heading.or(outline),
            bidi,
            snap_to_grid: get("snapToGrid").unwrap_or(true),
            hyphenate: self.auto_hyphenate && !get("suppressAutoHyphens").unwrap_or(false),
            style: style.into(),
        }
    }

    /// Character properties of a paragraph style, without direct formatting.
    fn char_base(&self, style: &str, cell: Option<&CellText>) -> Map {
        let mut m = self.defaults.rpr.clone();
        if let Some(c) = cell {
            lay(&mut m, &c.rpr);
        }
        if let Some(s) = self.styles.get(style) {
            lay(&mut m, &s.rpr);
        }
        m
    }

    /// Formatting of a run in a paragraph with style `para`.
    pub fn run(&self, para: &str, cell: Option<&CellText>, run: &Props) -> CharFormat {
        self.finish(self.over(self.char_base(para, cell), direct(run)))
    }

    /// All that is said about letters: by hand, by their style, and by that of the paragraph.
    pub(crate) fn letters(&self, para: &str, cell: Option<&CellText>, run: &Props) -> BTreeMap<String, El> {
        self.over(self.char_base(para, cell), direct(run))
    }

    /// Formatting of the paragraph mark, which sets the height of an empty paragraph.
    pub fn mark(&self, para: &str, cell: Option<&CellText>, p: &Props) -> CharFormat {
        self.finish(self.over(self.char_base(para, cell), read(p.el("rPr").as_ref())))
    }

    /// Formatting of a list number or bullet (NU-15).
    pub fn label(&self, para: &str, cell: Option<&CellText>, p: &Props, label: &Label) -> CharFormat {
        let mut m = self.over(self.char_base(para, cell), read(p.el("rPr").as_ref()));
        // Underlining the paragraph mark does not underline its number.
        m.remove("u");
        lay(&mut m, &read(Some(&label.rpr)));
        self.finish(m)
    }

    fn over(&self, mut m: Map, own: Map) -> Map {
        if let Some(style) = own.get("rStyle").and_then(|e| self.styles.get(e.val()?)) {
            let mut layer = style.rpr.clone();
            for t in TOGGLES {
                // Toggles flip between the paragraph and character style (ST-05).
                if on(layer.get(t)) == Some(true) && on(m.get(t)) == Some(true) {
                    layer.insert(t.into(), El::new(&format!("w:{t}")).with("w:val", "0"));
                } else if on(layer.get(t)) == Some(false) {
                    layer.remove(t);
                }
            }
            lay(&mut m, &layer);
        }
        lay(&mut m, &own);
        m
    }

    fn finish(&self, m: Map) -> CharFormat {
        let flag = |k: &str| on(m.get(k)).unwrap_or(false);
        let half = |k: &str| m.get(k).and_then(|e| e.val()?.parse::<f32>().ok()).map(|n| n / 2.0);
        let fonts = m.get("rFonts");
        let font = |theme: &str, plain: &str| -> Option<Arc<str>> {
            let f = fonts?;
            f.attr(theme)
                .and_then(|t| self.theme.font(t, self.complex_script))
                .or_else(|| f.attr(plain).filter(|n| !n.is_empty()).map(Arc::from))
        };
        let ascii = font("w:asciiTheme", "w:ascii")
            .or_else(|| font("w:hAnsiTheme", "w:hAnsi"))
            .unwrap_or_else(|| "Times New Roman".into());
        let complex = font("w:cstheme", "w:cs").unwrap_or_else(|| ascii.clone());
        let twin = is_twin(&m);
        let [ascii, hansi, east] = if twin {
            [(); 3].map(|()| complex.clone())
        } else {
            let hansi = font("w:hAnsiTheme", "w:hAnsi").unwrap_or_else(|| ascii.clone());
            let east = font("w:eastAsiaTheme", "w:eastAsia").unwrap_or_else(|| ascii.clone());
            [ascii, hansi, east]
        };
        let u = m.get("u");
        let underline = match u.and_then(El::val) {
            None | Some("none") => None,
            Some("double" | "wavyDouble") => Some((LineStyle::Double, false)),
            Some("dotted") => Some((LineStyle::Dotted, false)),
            Some("dottedHeavy") => Some((LineStyle::Dotted, true)),
            Some("dash" | "dashLong") => Some((LineStyle::Dashed, false)),
            Some("dashedHeavy" | "dashLongHeavy") => Some((LineStyle::Dashed, true)),
            Some("dotDash" | "dotDotDash") => Some((LineStyle::DotDash, false)),
            Some("dashDotHeavy" | "dashDotDotHeavy") => Some((LineStyle::DotDash, true)),
            Some("wave") => Some((LineStyle::Wave, false)),
            Some("wavyHeavy") => Some((LineStyle::Wave, true)),
            Some(v) => Some((LineStyle::Single, v == "thick")),
        };
        let size = half("sz").filter(|s| *s > 0.0).unwrap_or(10.0);
        let size = half("szCs").filter(|s| twin && *s > 0.0).unwrap_or(size);
        let kern_from = half("kern").filter(|k| *k > 0.0);
        CharFormat {
            ascii,
            hansi,
            east,
            complex,
            size,
            bold: flag(if twin { "bCs" } else { "b" }),
            italic: flag(if twin { "iCs" } else { "i" }),
            caps: flag("caps"),
            small_caps: flag("smallCaps"),
            strike: flag("strike"),
            double_strike: flag("dstrike"),
            underline,
            underline_words: u.and_then(El::val) == Some("words"),
            underline_color: u.and_then(|e| self.color(e, "w:color")),
            color: m.get("color").and_then(|e| self.color(e, "w:val")),
            highlight: m.get("highlight").and_then(|e| highlight(e.val()?)),
            shade: self.shade(m.get("shd")),
            border: m.get("bdr").and_then(|e| self.border(e)),
            baseline: match m.get("vertAlign").and_then(El::val) {
                Some("superscript") => Baseline::Super,
                Some("subscript") => Baseline::Sub,
                _ => Baseline::Normal,
            },
            raise: half("position").unwrap_or(0.0),
            spacing: m.get("spacing").and_then(|e| twips(e.val()?)).unwrap_or(0.0),
            scale: m
                .get("w")
                .and_then(|e| e.val()?.trim_end_matches('%').parse::<f32>().ok())
                .unwrap_or(100.0)
                .clamp(1.0, 600.0)
                / 100.0,
            // KE-01 and KE-02: only from the given size up.
            kerning: kern_from.is_some_and(|k| size >= k),
            kern_from,
            ligatures: m.get("w14_ligatures").and_then(|e| e.attr("w14:val")).is_some_and(|v| v != "none"),
            hidden: flag("vanish"),
            rtl: flag("rtl"),
            lang: language(&m).or_else(|| m.get("lang")?.val()).unwrap_or("en-US").into(),
            style: m.get("rStyle").and_then(El::val).map(Arc::from),
        }
    }

    /// The style that a table has, or the one it has without a word about it.
    fn table_style(&self, t: &Group) -> Option<&Style> {
        let named = t.props.el("tblStyle").and_then(|e| self.styles.get(e.val()?));
        named.or_else(|| self.styles.get(self.default_table.as_ref()?))
    }

    /// The name of the style that a table asks for.
    pub fn table_style_name(&self, t: &Group) -> Option<&str> {
        self.info(t.props.el("tblStyle")?.val()?).map(|s| s.name.as_str())
    }

    pub fn table(&self, t: &Group) -> TableFormat {
        self.table_as(self.table_style(t), t, &Map::new())
    }

    /// TL-22: the format of a table as a row of it sees it, if that row says anything about it.
    pub fn table_in(&self, t: &Group, r: &Group) -> Option<TableFormat> {
        let other = crate::xml::parse_fragment(&r.shell).ok().filter(|_| !r.shell.is_empty())?;
        Some(self.table_as(self.table_style(t), t, &read(Some(&other))))
    }

    fn table_as(&self, style: Option<&Style>, t: &Group, other: &Map) -> TableFormat {
        let mut m =
            self.default_table.as_ref().and_then(|d| self.styles.get(d)).map_or_else(Map::new, |s| s.tblpr.clone());
        if let Some(s) = style {
            lay(&mut m, &s.tblpr);
        }
        lay(&mut m, &direct(&t.props));
        lay(&mut m, other);
        let edge = self.edges(m.get("tblBorders"));
        let inside = |n: &str| m.get("tblBorders").and_then(|b| self.border(b.get(n)?));
        let float = m.get("tblpPr").map(|e| {
            let n = |a: &str| tw(e, a).unwrap_or(0.0);
            let s = |a: &str| e.attr(a).map(str::to_string);
            TableFloat {
                x: n("w:tblpX"),
                y: n("w:tblpY"),
                align_x: s("w:tblpXSpec"),
                align_y: s("w:tblpYSpec").filter(|v| v != "inline"),
                anchor_x: s("w:horzAnchor").unwrap_or_else(|| "text".into()),
                anchor_y: s("w:vertAnchor").unwrap_or_else(|| "margin".into()),
                margins: Edges {
                    top: n("w:topFromText"),
                    left: n("w:leftFromText"),
                    bottom: n("w:bottomFromText"),
                    right: n("w:rightFromText"),
                },
            }
        });
        let grid = crate::xml::parse_fragment(&t.shell).ok();
        // TL-11: the usual room beside the text is that of the style that documents have for this.
        let beside = if self.default_table.is_some() { 5.4 } else { 0.5 };
        TableFormat {
            width: width(m.get("tblW")),
            fixed: m.get("tblLayout").and_then(|e| e.attr("w:type")) == Some("fixed"),
            indent: match width(m.get("tblInd")) {
                Width::Points(p) => p,
                _ => 0.0,
            },
            align: match m.get("jc").and_then(El::val) {
                Some("center") => Align::Center,
                Some("right" | "end") => Align::Right,
                _ => Align::Left,
            },
            borders: Edges {
                top: edge.top.flatten(),
                left: edge.left.flatten(),
                bottom: edge.bottom.flatten(),
                right: edge.right.flatten(),
            },
            inside_h: inside("w:insideH"),
            inside_v: inside("w:insideV"),
            margins: margins(m.get("tblCellMar"), Edges { top: 0.0, left: beside, bottom: 0.0, right: beside }),
            cell_spacing: spacing(m.get("tblCellSpacing")),
            float,
            bidi: on(m.get("bidiVisual")).unwrap_or(false),
            grid: grid
                .iter()
                .flat_map(El::els)
                .filter(|e| e.name == "w:gridCol")
                .map(|e| tw(e, "w:w").unwrap_or(0.0))
                .collect(),
        }
    }

    /// What the style of a table says about its cells.
    pub fn style_marks(&self, t: &Group) -> StyleMarks {
        let Some(s) = self.table_style(t) else { return StyleMarks::default() };
        let parts = || s.parts.values().chain([s]);
        StyleMarks {
            lines: s.parts.values().any(|p| p.tcpr.contains_key("tcBorders") || p.tblpr.contains_key("tblBorders")),
            shades: parts().any(|p| p.tcpr.contains_key("shd") || p.tblpr.contains_key("shd")),
        }
    }

    pub fn row(&self, t: &Group, r: &Group) -> RowFormat {
        let mut m = self.table_style(t).map_or_else(Map::new, |s| s.trpr.clone());
        lay(&mut m, &direct(&r.props));
        let height = m.get("trHeight").and_then(|e| Some((tw(e, "w:val")?, e.attr("w:hRule"))));
        // The number of columns decides how much memory a table takes, and a file can say anything.
        let count = |k: &str| m.get(k).and_then(|e| e.val()?.parse().ok()).unwrap_or(0).min(1000);
        RowFormat {
            height: match height {
                Some((h, Some("exact"))) => RowHeight::Exact(h),
                Some((h, _)) => RowHeight::AtLeast(h),
                None => RowHeight::Auto,
            },
            cant_split: on(m.get("cantSplit")).unwrap_or(false),
            header: on(m.get("tblHeader")).unwrap_or(false),
            grid_before: count("gridBefore"),
            grid_after: count("gridAfter"),
            cell_spacing: m.get("tblCellSpacing").map(|s| spacing(Some(s))),
            deleted: m.contains_key("del"),
        }
    }

    /// The formats of the cells of a table that has `size` rows and columns.
    pub fn cells<'a>(&'a self, t: &Group, table: &'a TableFormat, size: (usize, usize)) -> CellFormats<'a> {
        self.cells_as(self.table_style(t), Parts::of(t), table, size)
    }

    fn cells_as<'a>(
        &'a self,
        style: Option<&'a Style>,
        parts: Parts,
        table: &'a TableFormat,
        size: (usize, usize),
    ) -> CellFormats<'a> {
        CellFormats { formats: self, style, parts, table, size, own: HashMap::new(), known: HashMap::new() }
    }

    fn cell(&self, style: Option<&Style>, table: &TableFormat, own: &Map, parts: &[StylePart]) -> CellFormat {
        let mut m = Map::new();
        let mut text = CellText::default();
        // Borders of the whole table that a conditional part replaces inside its own area.
        let mut part_edges: Edges<Option<Option<Border>>> = Edges::default();
        if let Some(s) = style {
            m = s.tcpr.clone();
            (text.ppr, text.rpr) = (s.ppr.clone(), s.rpr.clone());
            for (name, inner) in parts {
                let Some(p) = s.parts.get(*name) else { continue };
                lay(&mut m, &p.tcpr);
                lay(&mut text.ppr, &p.ppr);
                lay(&mut text.rpr, &p.rpr);
                if let Some(b) = p.tcpr.get("tcBorders").or_else(|| p.tblpr.get("tblBorders")) {
                    let e = self.edges(Some(b));
                    let inside = |n: &str| b.get(n).map(|x| self.border(x));
                    let pick = |outer: bool, side: Option<Option<Border>>, between: &str, old| {
                        let new = if outer { side } else { inside(between) };
                        new.or(old)
                    };
                    part_edges = Edges {
                        top: pick(inner.top, e.top, "w:insideH", part_edges.top),
                        bottom: pick(inner.bottom, e.bottom, "w:insideH", part_edges.bottom),
                        left: pick(inner.left, e.left, "w:insideV", part_edges.left),
                        right: pick(inner.right, e.right, "w:insideV", part_edges.right),
                    };
                }
            }
        }
        m.remove("tcBorders");
        lay(&mut m, own);
        let direct = self.edges(own.get("tcBorders"));
        CellFormat {
            width: width(own.get("tcW")),
            span: span(own.get("gridSpan")),
            merge: Merge::of(own.get("vMerge")),
            borders: Edges {
                top: direct.top.or(part_edges.top),
                left: direct.left.or(part_edges.left),
                bottom: direct.bottom.or(part_edges.bottom),
                right: direct.right.or(part_edges.right),
            },
            shade: self.shade(m.get("shd")),
            margins: margins(m.get("tcMar"), table.margins),
            valign: match m.get("vAlign").and_then(El::val) {
                Some("center" | "both") => VAlign::Center,
                Some("bottom") => VAlign::Bottom,
                _ => VAlign::Top,
            },
            no_wrap: on(m.get("noWrap")).unwrap_or(false),
            hides_mark: on(m.get("hideMark")).unwrap_or(false),
            vertical_text: m
                .get("textDirection")
                .and_then(El::val)
                .is_some_and(|v| matches!(v, "btLr" | "tbRl" | "tbRlV" | "lr" | "rl")),
            text: Arc::new(text),
        }
    }

    /// How the cells of a small table look with a style that is known by this id, or that is new.
    pub(crate) fn sample(&self, id: Option<&str>, new: Option<&El>, parts: Parts, size: usize) -> Vec<Vec<SampleCell>> {
        let known = id.and_then(|i| self.styles.get(i));
        let mut fresh = Style::default();
        if known.is_none() {
            let base = self.default_table.as_ref().and_then(|d| self.styles.get(d));
            base.into_iter().for_each(|b| fresh.lay(b));
            new.into_iter().for_each(|e| fresh.lay(&Style::read(e)));
        }
        let style = Some(known.unwrap_or(&fresh));
        let props = Props::default().with("tblLook", Some(&parts.element().to_string()));
        let group = |kind, props| Group {
            id: NodeId::NONE,
            kind,
            attrs: String::new(),
            props,
            shell: String::new(),
            tail: String::new(),
            kids: vec![],
        };
        let (t, c) = (group(GroupKind::Table, props), group(GroupKind::Cell, Props::default()));
        let table = self.table_as(style, &t, &Map::new());
        let mut formats = self.cells_as(style, parts, &table, (size, size));
        let mut cell = |row: usize, column: usize| {
            let format = formats.of(&c, (row, column));
            let letters = self.run(self.default_style(), Some(&format.text), &Props::default());
            let outer = Edges { top: row == 0, bottom: row + 1 == size, left: column == 0, right: column + 1 == size };
            SampleCell {
                shade: format.shade,
                ink: letters.color,
                bold: letters.bold,
                borders: table.lines(&format, outer),
            }
        };
        (0..size).map(|r| (0..size).map(|c| cell(r, c)).collect()).collect()
    }

    /// List numbers and bullets for every paragraph of a story.
    pub fn labels(&self, story: &Story) -> IdMap<Label> {
        let mut out = IdMap::default();
        self.number(story, |p, label, _| drop(out.insert(p.id, label)));
        out
    }

    /// The list that a number belongs to.
    pub(crate) fn list(&self, num: i32) -> Option<&str> {
        self.numbering.list(num)
    }

    /// Goes through a story and gives each paragraph in a list its label, with the counts so far and the list.
    pub(crate) fn number(&self, story: &Story, mut f: impl FnMut(&Arc<Para>, Label, (&Counters, i32))) {
        let mut counters = self.numbering.counters();
        // Few paragraphs differ in what decides this, and there can be many of them.
        let mut known = HashMap::new();
        // An empty paragraph that is there only to end a section has no number (NU-18).
        for p in story.paras().into_iter().filter(|p| !(p.props.has("sectPr") && p.shows_nothing())) {
            let key = (p.props.get("pStyle"), p.props.get("numPr"));
            if let Some(list) = *known.entry(key).or_insert_with(|| self.list_of(p))
                && let Some(label) = counters.next(list.0, list.1)
            {
                f(p, label, (&counters, list.0));
            }
        }
    }

    /// The headings that are numbered by their own style, with their level and number. These are the chapters
    /// that page numbers can begin with (HD-10).
    pub fn chapters(&self, story: &Story, labels: &IdMap<Label>) -> HashMap<NodeId, (usize, Arc<str>)> {
        let list = |(num, level)| (self.numbering.list(num), level);
        let mut known = HashMap::new();
        let chapter = |p: &Arc<Para>| {
            let label = labels.get(&p.id)?;
            let style = self.style_of(&p.props);
            let of_style = known.entry(style.clone()).or_insert_with(|| {
                let level = self.info(&style).and_then(|s| heading_level(&s.name))?;
                Some((level, list(self.list_of_style(&style)?)))
            });
            let (level, own) = (*of_style)?;
            (own == list(self.list_of(p)?)).then(|| (p.id, (level, label.number().into())))
        };
        story.paras().into_iter().filter_map(chapter).collect()
    }

    /// The list and level that come with a paragraph style.
    pub(crate) fn list_of_style(&self, style: &str) -> Option<(i32, usize)> {
        self.numbering.level_of(None, self.styles.get(style).and_then(|s| s.ppr.get("numPr")), style)
    }

    /// The list and level of a paragraph, from itself or its style.
    pub fn list_of(&self, p: &Para) -> Option<(i32, usize)> {
        let style = self.style_of(&p.props);
        self.numbering.level_of(
            p.props.el("numPr").as_ref(),
            self.styles.get(&style).and_then(|s| s.ppr.get("numPr")),
            &style,
        )
    }
}

/// A part of a table style that applies to a cell, and which sides of the cell lie on the outside of
/// that part.
type StylePart = (&'static str, Edges<bool>);

/// Works out the formats of the cells of one table. Most of them say the same and are in the same parts
/// of the table, so that there are few different ones.
pub struct CellFormats<'a> {
    formats: &'a Formats,
    style: Option<&'a Style>,
    parts: Parts,
    table: &'a TableFormat,
    /// The rows and columns of the table.
    size: (usize, usize),
    /// What cells say, and a number for each.
    own: HashMap<Props, (usize, Map)>,
    known: HashMap<(usize, Vec<StylePart>), CellFormat>,
}

impl CellFormats<'_> {
    /// The format of a cell by its row and first column.
    pub fn of(&mut self, c: &Group, at: (usize, usize)) -> CellFormat {
        let next = self.own.len();
        let (n, own) = match self.own.get(&c.props) {
            Some(o) => o,
            None => self.own.entry(c.props.clone()).or_insert_with(|| (next, direct(&c.props))),
        };
        let parts =
            self.style.map_or_else(Vec::new, |s| conditions(self.parts, s, at, span(own.get("gridSpan")), self.size));
        let make = |key: &(usize, Vec<StylePart>)| self.formats.cell(self.style, self.table, own, &key.1);
        self.known.entry((*n, parts)).or_insert_with_key(make).clone()
    }
}

/// The parts of a table style that apply to a cell, weakest first (ST-09).
fn conditions(
    on: Parts,
    s: &Style,
    (row, col): (usize, usize),
    span: usize,
    (rows, cols): (usize, usize),
) -> Vec<StylePart> {
    let first_row = on.header && row == 0;
    let last_row = on.total && row + 1 == rows && rows > 1;
    let first_col = on.first && col == 0;
    let last_col = on.last && col + span >= cols && cols > 1;
    let band = |key: &str| s.tblpr.get(key).and_then(|e| e.val()?.parse::<usize>().ok()).unwrap_or(0);
    let mut out = Vec::new();
    let (left, right) = (col == 0, col + span >= cols);
    let size = band("tblStyleRowBandSize");
    if on.rows && size > 0 && !first_row && !last_row {
        let r = row - usize::from(on.header && row > 0);
        let name = if (r / size).is_multiple_of(2) { "band1Horz" } else { "band2Horz" };
        out.push((name, Edges { top: r % size == 0, bottom: r % size == size - 1 || row + 1 == rows, left, right }));
    }
    let size = band("tblStyleColBandSize");
    if on.columns && size > 0 && !first_col && !last_col {
        let c = col - usize::from(on.first && col > 0);
        let name = if (c / size).is_multiple_of(2) { "band1Vert" } else { "band2Vert" };
        out.push((
            name,
            Edges { top: row == 0, bottom: row + 1 == rows, left: c % size == 0, right: c % size == size - 1 || right },
        ));
    }
    let column = Edges { top: row == 0, bottom: row + 1 == rows, left: true, right: true };
    let across = Edges { top: true, bottom: true, left, right };
    let all = Edges { top: true, bottom: true, left: true, right: true };
    for (active, name, edges) in [
        (first_col, "firstCol", column),
        (last_col, "lastCol", column),
        (first_row, "firstRow", across),
        (last_row, "lastRow", across),
        (first_row && first_col, "nwCell", all),
        (first_row && last_col, "neCell", all),
        (last_row && first_col, "swCell", all),
        (last_row && last_col, "seCell", all),
    ] {
        if active {
            out.push((name, edges));
        }
    }
    out
}

pub fn heading_level(name: &str) -> Option<usize> {
    let n = name.to_ascii_lowercase();
    n.strip_prefix("heading ")?.trim().parse::<usize>().ok().filter(|n| (1..=9).contains(n)).map(|n| n - 1)
}

fn style_info(e: &El) -> Option<StyleInfo> {
    let text = |n: &str| e.get(n).and_then(El::val).map(Arc::<str>::from);
    Some(StyleInfo {
        id: e.attr("w:styleId")?.into(),
        name: e.get("w:name").and_then(El::val).unwrap_or(e.attr("w:styleId")?).to_string(),
        kind: match e.attr("w:type") {
            Some("character") => StyleKind::Character,
            Some("table") => StyleKind::Table,
            Some("numbering") => StyleKind::Numbering,
            _ => StyleKind::Paragraph,
        },
        next: text("w:next"),
        based_on: text("w:basedOn"),
        link: text("w:link"),
        quick: on(e.get("w:qFormat")).unwrap_or(false),
        hidden: on(e.get("w:semiHidden")).unwrap_or(false) || on(e.get("w:hidden")).unwrap_or(false),
        priority: e.get("w:uiPriority").and_then(|p| p.val()?.parse().ok()).unwrap_or(0),
    })
}

pub(crate) fn tab(e: &El) -> Option<Tab> {
    let align = match e.val() {
        Some("clear") => return None,
        Some("center") => TabAlign::Center,
        Some("right" | "end") => TabAlign::Right,
        Some("decimal") => TabAlign::Decimal,
        Some("bar") => TabAlign::Bar,
        _ => TabAlign::Left,
    };
    Some(Tab { at: tw(e, "w:pos")?, align, leader: leader(e) })
}

/// The character that fills the space in front of a tab stop.
pub fn leader(e: &El) -> Option<char> {
    let name = e.attr("w:leader")?;
    // Word draws a heavy line like any other.
    if name == "heavy" { Some('_') } else { LEADERS.iter().find(|l| l.1 == name).map(|l| l.0) }
}

fn width(e: Option<&El>) -> Width {
    let Some(e) = e else { return Width::Auto };
    let w = e.attr("w:w").unwrap_or("0");
    let percent = w.strip_suffix('%').and_then(|p| p.parse::<f32>().ok()).map(|p| p / 100.0);
    match (e.attr("w:type"), percent) {
        (_, Some(p)) if p > 0.0 => Width::Part(p),
        (Some("pct"), _) => w.parse::<f32>().ok().filter(|p| *p > 0.0).map_or(Width::Auto, |p| Width::Part(p / 5000.0)),
        (Some("auto" | "nil"), _) => Width::Auto,
        // Zero means nothing was decided (TL-07), except for indents, where both read as zero.
        _ => twips(w).filter(|p| *p != 0.0).map_or(Width::Auto, Width::Points),
    }
}

fn margins(e: Option<&El>, base: Edges<f32>) -> Edges<f32> {
    let side = |names: [&str; 2], base: f32| names.iter().find_map(|n| tw(e?.get(n)?, "w:w")).unwrap_or(base);
    Edges {
        top: side(["w:top", "w:top"], base.top),
        left: side(["w:left", "w:start"], base.left),
        bottom: side(["w:bottom", "w:bottom"], base.bottom),
        right: side(["w:right", "w:end"], base.right),
    }
}

/// The fifteen highlighter colours.
pub const HIGHLIGHTS: [(&str, Rgb); 15] = [
    ("yellow", Rgb(255, 255, 0)),
    ("green", Rgb(0, 255, 0)),
    ("cyan", Rgb(0, 255, 255)),
    ("magenta", Rgb(255, 0, 255)),
    ("blue", Rgb(0, 0, 255)),
    ("red", Rgb(255, 0, 0)),
    ("darkBlue", Rgb(0, 0, 128)),
    ("darkCyan", Rgb(0, 128, 128)),
    ("darkGreen", Rgb(0, 128, 0)),
    ("darkMagenta", Rgb(128, 0, 128)),
    ("darkRed", Rgb(128, 0, 0)),
    ("darkYellow", Rgb(128, 128, 0)),
    ("darkGray", Rgb(128, 128, 128)),
    ("lightGray", Rgb(192, 192, 192)),
    ("black", Rgb(0, 0, 0)),
];

fn highlight(name: &str) -> Option<Rgb> {
    HIGHLIGHTS.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

/// Rows of a table and their cells, looking through content controls.
pub fn rows_of(t: &Group) -> Vec<(&Arc<Group>, Vec<&Arc<Group>>)> {
    t.parts(GroupKind::Row).into_iter().map(|r| (r, r.parts(GroupKind::Cell))).collect()
}
