//! The styles for tables that every document can use. Word knows them by name, so a file only carries
//! the ones it uses.
use crate::{
    format::{Border, Edges, Formats, Rgb, StyleKind},
    model::*,
    order,
    theme::{Paint, Theme},
    xml::El,
};

/// Which parts of a table its style makes stand out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Parts {
    /// The first row.
    pub header: bool,
    /// The last row.
    pub total: bool,
    /// Every other row.
    pub rows: bool,
    /// The first column.
    pub first: bool,
    /// The last column.
    pub last: bool,
    /// Every other column.
    pub columns: bool,
}

/// Where a style is found among those to choose from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StyleGroup {
    /// Only this document has it.
    Own,
    Plain,
    Grid,
    List,
}

/// A style for tables to choose from.
#[derive(Clone, Debug, PartialEq)]
pub struct TableStyle {
    /// Its name in the file, and as people see it.
    pub name: String,
    pub shown: String,
    pub group: StyleGroup,
    /// How a small table with this style looks, by row and column.
    pub sample: Vec<Vec<SampleCell>>,
}

/// How many rows and columns samples have.
pub const SAMPLE: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SampleCell {
    pub shade: Option<Rgb>,
    /// The colour of its text.
    pub ink: Option<Rgb>,
    pub bold: bool,
    pub borders: Edges<Option<Border>>,
}

/// What tells the parts of a table: the attributes for them, and their bits in older files. Those for
/// bands say that there are none.
const MARKS: [(&str, u32); 6] = [
    ("w:firstRow", 0x20),
    ("w:lastRow", 0x40),
    ("w:firstColumn", 0x80),
    ("w:lastColumn", 0x100),
    ("w:noHBand", 0x200),
    ("w:noVBand", 0x400),
];

impl Parts {
    /// What a table says. Without a word about it, it is what new tables have.
    pub fn of(t: &Group) -> Parts {
        let look = t.props.el("tblLook");
        let bits = look.as_ref().and_then(|e| u32::from_str_radix(e.val()?, 16).ok()).unwrap_or(0x04A0);
        let [header, total, first, last, rows, columns] =
            MARKS.map(|(name, bit)| match look.as_ref().and_then(|e| e.attr(name)) {
                Some(v) => matches!(v, "1" | "true" | "on"),
                None => bits & bit != 0,
            });
        Parts { header, total, rows: !rows, first, last, columns: !columns }
    }

    pub(crate) fn element(self) -> El {
        let on = [self.header, self.total, self.first, self.last, !self.rows, !self.columns];
        let bits: u32 = MARKS.iter().zip(on).filter(|(_, on)| *on).map(|(m, _)| m.1).sum();
        let look = El::new("w:tblLook").with("w:val", format!("{bits:04X}"));
        MARKS.iter().zip(on).fold(look, |e, (m, on)| e.with(m.0, if on { "1" } else { "0" }))
    }
}

/// A style in few words: what it says about the whole table, and then about its parts.
///
/// - `tlb=4:c99` are lines at the top, left and bottom, four eighths of a point wide. `D` stands for
///   double ones, `h` and `v` for those between cells, and `nil` for none.
/// - `fill` is the colour behind cells and `ink` that of the text. A colour is `c` for the one of the
///   style, `w` for the background and `k` for the text, with how much of it is left after mixing it with
///   white or black. For lines there is `auto` too.
/// - `b`, `i` and `caps` are for bold, italic and capital letters, `title` for those of headings, and
///   `right` for text at the right.
struct Spec {
    name: &'static str,
    order: u32,
    says: &'static str,
}

const fn spec(name: &'static str, order: u32, says: &'static str) -> Spec {
    Spec { name, order, says }
}

const PLAIN: [Spec; 7] = [
    spec("Table Grid", 39, "tlbrhv=4:auto"),
    spec("Grid Table Light", 40, "tlbrhv=4:wBF"),
    spec(
        "Plain Table 1",
        41,
        "tlbrhv=4:wBF; firstRow b; lastRow b t=D4:wBF; firstCol b; lastCol b; band1Vert fill=wF2; band1Horz fill=wF2",
    ),
    spec(
        "Plain Table 2",
        42,
        "tb=4:k80; firstRow b b=4:k80; lastRow b t=4:k80; firstCol b; lastCol b; band1Vert lr=4:k80; \
         band2Vert lr=4:k80; band1Horz tb=4:k80",
    ),
    spec(
        "Plain Table 3",
        43,
        "; firstRow b caps b=4:k80; lastRow b caps t=nil; firstCol b caps r=4:k80; lastCol b caps l=nil; \
         band1Vert fill=wF2; band1Horz fill=wF2; neCell l=nil; nwCell r=nil",
    ),
    spec("Plain Table 4", 44, "; firstRow b; lastRow b; firstCol b; lastCol b; band1Vert fill=wF2; band1Horz fill=wF2"),
    spec(
        "Plain Table 5",
        45,
        "; firstRow title b=4:k80 fill=w; lastRow title t=4:k80 fill=w; firstCol right title r=4:k80 fill=w; \
         lastCol title l=4:k80 fill=w; band1Vert fill=wF2; band1Horz fill=wF2; neCell l=nil; nwCell r=nil; \
         seCell l=nil; swCell r=nil",
    ),
];

/// Those that come in the colour of the text and in each of the accents.
const GRID: [Spec; 7] = [
    spec("Grid Table 1 Light", 46, "tlbrhv=4:c66; firstRow b b=12:c99; lastRow b t=D2:c99; firstCol b; lastCol b"),
    spec(
        "Grid Table 2",
        47,
        "tbhv=2:c99; firstRow b thv=nil b=12:c99 fill=w; lastRow b t=D2:c99 bhv=nil fill=w; firstCol b; lastCol b; \
         band1Vert fill=c33; band1Horz fill=c33",
    ),
    spec(
        "Grid Table 3",
        48,
        "tlbrhv=4:c99; firstRow b tlrhv=nil fill=w; lastRow b lbrhv=nil fill=w; firstCol right i tlbhv=nil fill=w; \
         lastCol i tbrhv=nil fill=w; band1Vert fill=c33; band1Horz fill=c33; neCell b=4:c99; nwCell b=4:c99; \
         seCell t=4:c99; swCell t=4:c99",
    ),
    spec(
        "Grid Table 4",
        49,
        "tlbrhv=4:c99; firstRow b ink=w tlbr=4:c hv=nil fill=c; lastRow b t=D4:c; firstCol b; lastCol b; \
         band1Vert fill=c33; band1Horz fill=c33",
    ),
    spec(
        "Grid Table 5 Dark",
        50,
        "tlbrhv=4:w fill=c33; firstRow b ink=w tlr=4:w hv=nil fill=c; lastRow b ink=w lbr=4:w hv=nil fill=c; \
         firstCol b ink=w tlb=4:w v=nil fill=c; lastCol b ink=w tbr=4:w v=nil fill=c; band1Vert fill=c66; \
         band1Horz fill=c66",
    ),
    spec(
        "Grid Table 6 Colorful",
        51,
        "ink=cBF tlbrhv=4:c99; firstRow b b=12:c99; lastRow b t=D4:c99; firstCol b; lastCol b; \
         band1Vert fill=c33; band1Horz fill=c33",
    ),
    spec(
        "Grid Table 7 Colorful",
        52,
        "ink=cBF tlbrhv=4:c99; firstRow b tlrhv=nil fill=w; lastRow b lbrhv=nil fill=w; \
         firstCol right i tlbhv=nil fill=w; lastCol i tbrhv=nil fill=w; band1Vert fill=c33; band1Horz fill=c33; \
         neCell b=4:c99; nwCell b=4:c99; seCell t=4:c99; swCell t=4:c99",
    ),
];

const LIST: [Spec; 7] = [
    spec(
        "List Table 1 Light",
        46,
        "; firstRow b b=4:c99; lastRow b t=4:c99; firstCol b; lastCol b; band1Vert fill=c33; band1Horz fill=c33",
    ),
    spec(
        "List Table 2",
        47,
        "tbh=4:c99; firstRow b; lastRow b; firstCol b; lastCol b; band1Vert fill=c33; band1Horz fill=c33",
    ),
    spec(
        "List Table 3",
        48,
        "tlbr=4:c; firstRow b ink=w fill=c; lastRow b t=D4:c fill=w; firstCol b r=nil fill=w; lastCol b l=nil fill=w; \
         band1Vert lr=4:c; band1Horz tb=4:c h=nil; neCell lb=nil; nwCell br=nil; seCell t=D4:c l=nil; \
         swCell t=D4:c r=nil",
    ),
    spec(
        "List Table 4",
        49,
        "tlbrh=4:c99; firstRow b ink=w tlbr=4:c h=nil fill=c; lastRow b t=D4:c99; firstCol b; lastCol b; \
         band1Vert fill=c33; band1Horz fill=c33",
    ),
    spec(
        "List Table 5 Dark",
        50,
        "ink=w tlbr=24:c fill=c; firstRow b b=18:w; lastRow b t=4:w; firstCol b r=4:w; lastCol b l=4:w; \
         band1Vert lr=4:w; band2Vert lr=4:w; band1Horz tb=4:w; neCell l=nil; nwCell r=nil; seCell tl=nil; \
         swCell tr=nil",
    ),
    spec(
        "List Table 6 Colorful",
        51,
        "ink=cBF tb=4:c; firstRow b b=4:c; lastRow b t=D4:c; firstCol b; lastCol b; band1Vert fill=c33; \
         band1Horz fill=c33",
    ),
    spec(
        "List Table 7 Colorful",
        52,
        "ink=cBF; firstRow title b=4:c fill=w; lastRow title t=4:c fill=w; firstCol right title r=4:c fill=w; \
         lastCol title l=4:c fill=w; band1Vert fill=c33; band1Horz fill=c33; neCell l=nil; nwCell r=nil; \
         seCell l=nil; swCell r=nil",
    ),
];

const ACCENTS: [&str; 7] = ["text1", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6"];

const TITLE: &str = "<w:rFonts w:asciiTheme=\"majorHAnsi\" w:eastAsiaTheme=\"majorEastAsia\" w:hAnsiTheme=\"majorHAnsi\" \
                     w:cstheme=\"majorBidi\"/><w:i/><w:iCs/><w:sz w:val=\"26\"/>";

impl Spec {
    /// The colour written as `code`, where `own` is the one of the style. `None` stands for that of the
    /// text on the page.
    fn paint(code: &str, own: &'static str, theme: &Theme) -> Option<Paint> {
        let (of, part) = code.split_at(1);
        let name = match of {
            "c" => own,
            "w" => "background1",
            "k" => "text1",
            _ => return None,
        };
        let part = u8::from_str_radix(part, 16).ok();
        // Black does not get darker.
        let part = part.filter(|p| !(name == "text1" && *p == 0xBF));
        let darker = name == "background1" || part == Some(0xBF);
        Some(theme.paint(name, part, darker))
    }

    /// Reads what it says about the whole table or about a part of it.
    fn said(says: &str, own: &'static str, theme: &Theme) -> Said {
        let mut out = Said::default();
        for word in says.split_whitespace() {
            let Some((of, how)) = word.split_once('=') else {
                match word {
                    "b" => out.run += "<w:b/><w:bCs/>",
                    "i" => out.run += "<w:i/><w:iCs/>",
                    "caps" => out.run += "<w:caps/>",
                    "title" => out.run += TITLE,
                    "right" => out.para += "<w:jc w:val=\"right\"/>",
                    _ => debug_assert!(false, "{word:?} says nothing about a table"),
                }
                continue;
            };
            match of {
                "ink" => {
                    let ink = Self::paint(how, own, theme).map(|p| p.element("w:color", "w:val"));
                    out.run.extend(ink.map(|e| e.to_string()));
                }
                "fill" => {
                    let fill = Self::paint(how, own, theme).map(|p| p.fill("w:shd"));
                    out.fill.extend(fill.map(|e| e.with("w:val", "clear").with("w:color", "auto").to_string()));
                }
                _ => out.lines.extend(of.chars().map(|side| Self::line(side, how, own, theme))),
            }
        }
        out
    }

    fn line(side: char, how: &str, own: &'static str, theme: &Theme) -> El {
        let name = match side {
            't' => "w:top",
            'l' => "w:left",
            'b' => "w:bottom",
            'r' => "w:right",
            'h' => "w:insideH",
            _ => "w:insideV",
        };
        let Some((width, color)) = how.split_once(':') else { return El::new(name).with("w:val", "nil") };
        let e = match Self::paint(color, own, theme) {
            Some(p) => p.element(name, "w:color"),
            None => El::new(name).with("w:color", "auto"),
        };
        let style = if width.starts_with('D') { "double" } else { "single" };
        e.with("w:val", style).with("w:sz", width.trim_start_matches('D')).with("w:space", "0")
    }

    /// The definition of the style in one of its colours.
    fn style(&self, color: usize, theme: &Theme) -> El {
        let mut parts = self.says.split(';');
        let own = ACCENTS[color];
        let whole = Self::said(parts.next().unwrap_or_default(), own, theme);
        let (mut name, mut id) = (self.name.to_string(), self.name.replace(' ', ""));
        // Word shows this one the other way round.
        if name == "Grid Table Light" {
            id = "TableGridLight".to_string();
        }
        if color > 0 {
            name += &format!(" Accent {color}");
            id += &format!("-Accent{color}");
        }
        let order = self.order;
        let mut xml = format!(
            "<w:style w:type=\"table\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"TableNormal\"/>\
             <w:uiPriority w:val=\"{order}\"/><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr>"
        );
        // The first two have no parts that could stand out.
        let bands = match self.says.contains(';') {
            true => "<w:tblStyleRowBandSize w:val=\"1\"/><w:tblStyleColBandSize w:val=\"1\"/>",
            false => "",
        };
        xml += &some("rPr", &whole.run);
        xml += &format!("<w:tblPr>{bands}{}</w:tblPr>", whole.lines("tblBorders"));
        xml += &some("tcPr", &whole.fill);
        for (part, says) in parts.filter_map(|p| p.trim().split_once(' ')) {
            let said = Self::said(says, own, theme);
            let cell = said.lines("tcBorders") + &said.fill;
            let all = [some("pPr", &said.para), some("rPr", &said.run), "<w:tblPr/>".into(), some("tcPr", &cell)];
            xml += &format!("<w:tblStylePr w:type=\"{part}\">{}</w:tblStylePr>", all.concat());
        }
        crate::xml::parse_fragment(&(xml + "</w:style>")).expect("the built-in styles are valid")
    }
}

/// What a style says about a table or a part of it, as in a file.
#[derive(Default)]
struct Said {
    para: String,
    run: String,
    lines: Vec<El>,
    fill: String,
}

impl Said {
    fn lines(&self, name: &str) -> String {
        let mut all = El::new("x");
        self.lines.iter().for_each(|l| order::place(&mut all, l.clone(), order::SIDES));
        some(name, &all.els().map(El::to_string).collect::<String>())
    }
}

/// An element, unless there is nothing in it.
fn some(name: &str, inside: &str) -> String {
    if inside.is_empty() { String::new() } else { format!("<w:{name}>{inside}</w:{name}>") }
}

/// All of them, in the order in which they are offered.
pub(crate) fn usual(theme: &Theme) -> Vec<(StyleGroup, El)> {
    let plain = PLAIN.iter().map(|s| (StyleGroup::Plain, s.style(0, theme)));
    let colored = |group: StyleGroup, all: &'static [Spec]| {
        all.iter().flat_map(move |s| (0..ACCENTS.len()).map(move |c| (group, s.style(c, theme))))
    };
    plain.chain(colored(StyleGroup::Grid, &GRID)).chain(colored(StyleGroup::List, &LIST)).collect()
}

/// The name of a style as Word shows it.
pub fn shown_name(name: &str) -> String {
    match name {
        "Grid Table Light" => "Table Grid Light".to_string(),
        _ => name.replace(" Accent ", " - Accent "),
    }
}

impl Formats {
    /// The styles for tables to choose from, each with a sample of a table that has these parts.
    pub fn table_styles(&self, parts: Parts) -> Vec<TableStyle> {
        let usual = usual(self.theme());
        let name = |e: &El| e.get("w:name").and_then(El::val).unwrap_or_default().to_string();
        let own = self
            .list
            .iter()
            .filter(|s| s.kind == StyleKind::Table && !s.hidden && !s.name.eq_ignore_ascii_case("Normal Table"));
        let own = own.filter(|s| !usual.iter().any(|(_, e)| name(e).eq_ignore_ascii_case(&s.name)));
        let own = own.map(|s| (StyleGroup::Own, s.name.clone(), None));
        let all = own.chain(usual.iter().map(|(g, e)| (*g, name(e), Some(e))));
        all.map(|(group, name, e)| TableStyle {
            shown: shown_name(&name),
            group,
            // The document may have its own idea of a style that all know.
            sample: self.sample(self.named(&name).map(|s| &*s.id), e, parts, SAMPLE),
            name,
        })
        .collect()
    }
}
