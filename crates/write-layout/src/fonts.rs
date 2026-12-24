//! Finds the font to use for each character and knows how tall its lines are.
use fontdb::{Database, Family, Query, Source, Stretch, Style, Weight};
use skrifa::{FontRef, MetadataProvider, instance::LocationRef, instance::Size, raw::TableProvider};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Arc,
};

/// An index into [`Fonts`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FaceId(pub u16);

pub struct Face {
    /// Used for shaping and for looking up characters.
    pub font: harfrust::Font,
    /// The font file. Several faces can share one file.
    pub data: Arc<Vec<u8>>,
    pub index: u32,
    pub family: String,
    pub weight: u16,
    pub italic: bool,
    /// Font units per em.
    pub upem: f32,
    /// Height above and below the baseline for one line, as a part of the font size.
    pub ascent: f32,
    pub descent: f32,
    pub underline: (f32, f32),
    pub strike: (f32, f32),
    pub x_height: f32,
    pub cap_height: f32,
    /// Whoever made it does not want it inside of other files.
    pub restricted: bool,
}

impl Face {
    fn read(data: Arc<Vec<u8>>, index: u32, info: &fontdb::FaceInfo) -> Option<Face> {
        let font = FontRef::from_index(&data, index).ok()?;
        let upem = f32::from(font.head().ok()?.units_per_em());
        let hhea = font.hhea().ok()?;
        let (h_up, h_down, h_gap) = (
            f32::from(hhea.ascender().to_i16()),
            -f32::from(hhea.descender().to_i16()),
            f32::from(hhea.line_gap().to_i16()),
        );
        // LH-01 to LH-04: Word's line is the Windows box, plus whatever the other box adds.
        let (mut up, mut down) = (h_up, h_down);
        let mut gap = h_gap.max(0.0);
        if let Ok(os2) = font.os2() {
            if os2.fs_selection().bits() & (1 << 7) != 0 {
                up = f32::from(os2.s_typo_ascender());
                down = -f32::from(os2.s_typo_descender());
                gap = f32::from(os2.s_typo_line_gap()).max(0.0);
            } else {
                let (w_up, w_down) = (f32::from(os2.us_win_ascent()), f32::from(os2.us_win_descent()));
                if w_up + w_down > 0.0 {
                    gap = (h_up + h_down + h_gap - w_up - w_down).max(0.0);
                    (up, down) = (w_up, w_down);
                }
            }
        }
        let m = font.metrics(Size::unscaled(), LocationRef::default());
        let part = |v: f32| v / upem;
        let line = |d: Option<skrifa::metrics::Decoration>, offset: f32| {
            d.map_or((offset, 0.05), |d| (part(d.offset), part(d.thickness).clamp(0.02, 0.2)))
        };
        let shared: Arc<dyn AsRef<[u8]> + Send + Sync> = data.clone();
        let shaping = harfrust::Font::new(shared, index)?;
        Some(Face {
            font: shaping,
            family: info.families.first().map(|f| f.0.clone()).unwrap_or_default(),
            weight: info.weight.0,
            italic: info.style != Style::Normal,
            ascent: part(up + gap),
            descent: part(down),
            underline: line(m.underline, -0.1),
            strike: line(m.strikeout, 0.28),
            x_height: m.x_height.map_or(0.5, part),
            cap_height: m.cap_height.map_or(0.7, part),
            // The licence forbids it, or allows only the pictures of letters that some fonts have.
            restricted: font.os2().is_ok_and(|o| o.fs_type() & 0xF == 2 || o.fs_type() & 0x200 != 0),
            upem,
            index,
            data,
        })
    }

    pub fn has(&self, c: char) -> bool {
        self.glyph(c).is_some()
    }
    pub fn glyph(&self, c: char) -> Option<u32> {
        self.font.charmap().map_unicode(c).map(|g| g.to_u32()).filter(|g| *g != 0)
    }
}

/// Stands in for fonts that have signs in place of letters.
pub const SIGNS: &str = "Noto Symbols CF";

/// Fonts that take the same space as well-known ones, so lines break in the same places. The name
/// in the document never changes. Measured in docs/riset/03-aturan-tata-letak-word.md, B.6.
const STAND_INS: &[(&str, &[&str])] = &[
    ("calibri", &["Carlito"]),
    ("calibri light", &["Carlito"]),
    ("cambria", &["Caladea CF", "Caladea"]),
    ("cambria math", &["Caladea CF", "Caladea"]),
    ("arial", &["Liberation Sans", "Arimo"]),
    ("helvetica", &["Liberation Sans", "Arimo"]),
    ("helvetica neue", &["Liberation Sans", "Arimo"]),
    ("times new roman", &["Liberation Serif", "Tinos"]),
    ("times", &["Liberation Serif", "Tinos"]),
    ("courier new", &["Liberation Mono", "Cousine"]),
    ("courier", &["Liberation Mono", "Cousine"]),
    ("consolas", &["Liberation Mono", "Cousine"]),
    ("aptos", &["Intos"]),
    ("aptos display", &["Intos Display", "Intos"]),
    ("georgia", &["Gelasio CF", "Gelasio"]),
    ("segoe ui", &["Sindar CF", "Selawik"]),
    ("verdana", &["Varda CF", "DejaVu Sans"]),
    ("tahoma", &["Tulkas CF", "DejaVu Sans"]),
    ("arial narrow", &["Arimo Narrow CF", "Liberation Sans Narrow"]),
    ("comic sans ms", &["Comic Relief CF", "Comic Relief", "Comic Neue"]),
    ("symbol", &[SIGNS]),
    ("wingdings", &[SIGNS]),
    ("wingdings 2", &[SIGNS]),
    ("wingdings 3", &[SIGNS]),
    ("webdings", &[SIGNS]),
];

/// Height above and below the baseline of fonts that are not free to come with Write, so that text
/// in a font that stands in for them still takes the same height.
const HEIGHTS: &[(&str, f32, f32)] = &[
    ("symbol", 1.005, 0.220),
    ("wingdings", 0.899, 0.211),
    ("wingdings 2", 0.843, 0.211),
    ("wingdings 3", 0.938, 0.211),
    ("webdings", 0.800, 0.200),
    ("georgia", 0.917, 0.219),
    ("verdana", 1.005, 0.210),
    ("tahoma", 1.000, 0.207),
    ("microsoft sans serif", 0.922, 0.210),
    ("trebuchet ms", 0.939, 0.222),
    ("segoe ui", 1.079, 0.251),
    ("segoe ui symbol", 1.079, 0.251),
    ("comic sans ms", 1.102, 0.292),
    ("arial narrow", 0.936, 0.212),
    ("arial black", 1.101, 0.310),
    ("cambria math", 0.950, 0.222),
    ("century gothic", 1.006, 0.220),
];

/// How tall lines of a font are that is known only by name.
pub fn heights(name: &str) -> Option<(f32, f32)> {
    let name = name.trim();
    HEIGHTS.iter().find(|(n, ..)| n.eq_ignore_ascii_case(name)).map(|(_, up, down)| (*up, *down))
}

/// Serif fonts without a stand-in. Anything else falls back to a sans.
const SERIFS: &[&str] = &[
    "garamond",
    "palatino",
    "baskerville",
    "bookman",
    "century",
    "didot",
    "bodoni",
    "minion",
    "times",
    "roman",
    "serif",
    "antiqua",
    "caslon",
    "constantia",
    "goudy",
    "perpetua",
    "sabon",
    "charter",
    "cmr",
    "latin modern",
    "traditional arabic",
];

/// All fonts on this computer and those that come with Write.
pub struct Fonts {
    db: Database,
    /// Those that came with Write.
    own: HashSet<fontdb::ID>,
    faces: Vec<Arc<Face>>,
    loaded: HashMap<fontdb::ID, FaceId>,
    files: HashMap<fontdb::ID, Arc<Vec<u8>>>,
    named: HashMap<(Arc<str>, bool, bool), FaceId>,
    fallback: HashMap<(char, bool, bool), Option<FaceId>>,
    /// Fonts by the groups of 256 characters that they have any of.
    groups: Option<HashMap<u32, Vec<fontdb::ID>>>,
}

impl Fonts {
    /// Loads the fonts in `bundled` and, if asked, those installed on this computer.
    pub fn new(bundled: &Path, system: bool) -> Self {
        let mut db = Database::new();
        db.load_fonts_dir(bundled);
        let own = db.faces().map(|f| f.id).collect();
        if system {
            db.load_system_fonts();
        }
        Fonts {
            db,
            own,
            faces: vec![],
            loaded: HashMap::new(),
            files: HashMap::new(),
            named: HashMap::new(),
            fallback: HashMap::new(),
            groups: None,
        }
    }

    pub fn face(&self, id: FaceId) -> &Arc<Face> {
        &self.faces[usize::from(id.0)]
    }
    /// Faces used so far. Ids are positions in this list.
    pub fn used(&self) -> &[Arc<Face>] {
        &self.faces
    }

    /// The fonts to choose from: those on this computer, and the familiar ones for which there is a
    /// stand-in. The stand-ins are not offered, as other programs do not know them.
    pub fn families(&self) -> Vec<String> {
        let installed = self.db.faces().filter(|f| !self.own.contains(&f.id));
        let mut v: Vec<String> =
            installed.filter_map(|f| f.families.first().map(|f| f.0.clone())).filter(|n| !n.starts_with('.')).collect();
        for (name, _) in STAND_INS {
            let known = self.drawn_with(name).is_some_and(|f| f != SIGNS);
            if known && !v.iter().any(|f| f.eq_ignore_ascii_case(name)) {
                v.push(title_case(name));
            }
        }
        v.sort_by_key(|n| n.to_lowercase());
        v.dedup();
        v
    }

    /// The family that letters of this font are drawn with: the font itself or an equal stand-in.
    pub fn drawn_with(&self, name: &str) -> Option<&str> {
        let here = |name: &str| {
            let family = |f: &fontdb::FaceInfo| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
            self.db.faces().find(|f| family(f)).and_then(|f| Some(f.families.first()?.0.as_str()))
        };
        let stand_ins = STAND_INS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or(&[][..], |(_, s)| *s);
        here(name).or_else(|| stand_ins.iter().find_map(|s| here(s)))
    }

    /// The face for a font name as written in the document.
    pub fn named(&mut self, name: &Arc<str>, bold: bool, italic: bool) -> Option<FaceId> {
        let key = (name.clone(), bold, italic);
        if let Some(id) = self.named.get(&key) {
            return Some(*id);
        }
        let lower = name.trim().to_lowercase();
        let mut names: Vec<&str> = vec![name.trim()];
        names.extend(STAND_INS.iter().find(|(n, _)| *n == lower).map(|(_, s)| *s).unwrap_or_default());
        names.push(if SERIFS.iter().any(|s| lower.contains(s)) { "Liberation Serif" } else { "Carlito" });
        names.extend(["Liberation Sans", "DejaVu Sans"]);
        let found = names.iter().find_map(|n| self.query(n, bold, italic));
        let id = found.or_else(|| self.db.faces().next().map(|f| f.id)).and_then(|id| self.load(id))?;
        self.named.insert(key, id);
        Some(id)
    }

    fn query(&self, family: &str, bold: bool, italic: bool) -> Option<fontdb::ID> {
        self.db.query(&Query {
            families: &[Family::Name(family)],
            weight: if bold { Weight::BOLD } else { Weight::NORMAL },
            stretch: Stretch::Normal,
            style: if italic { Style::Italic } else { Style::Normal },
        })
    }

    fn load(&mut self, id: fontdb::ID) -> Option<FaceId> {
        if let Some(f) = self.loaded.get(&id) {
            return Some(*f);
        }
        let info = self.db.face(id)?.clone();
        // Faces of one collection share the file in memory.
        let twin = self
            .db
            .faces()
            .find(|f| f.id != id && same_file(&f.source, &info.source) && self.files.contains_key(&f.id))
            .map(|f| f.id);
        let data = match twin.and_then(|t| self.files.get(&t)) {
            Some(d) => d.clone(),
            None => Arc::new(self.db.with_face_data(id, |d, _| d.to_vec())?),
        };
        let face = Face::read(data.clone(), info.index, &info)?;
        let new = FaceId(u16::try_from(self.faces.len()).ok()?);
        self.files.insert(id, data);
        self.faces.push(Arc::new(face));
        self.loaded.insert(id, new);
        Some(new)
    }

    fn draws(&self, id: fontdb::ID, c: char) -> bool {
        let glyph = |d: &[u8], i| FontRef::from_index(d, i).ok().and_then(|f| f.charmap().map(c));
        self.db.with_face_data(id, glyph).flatten().is_some_and(|g| g.to_u32() != 0)
    }

    /// A face that can draw `c`, for when the chosen one cannot.
    pub fn fallback(&mut self, c: char, bold: bool, italic: bool) -> Option<FaceId> {
        if let Some(f) = self.fallback.get(&(c, bold, italic)) {
            return *f;
        }
        // Which fonts were in use before makes no difference: a letter looks the same whenever it is
        // drawn.
        let mut found = ["Liberation Sans", "Carlito", "DejaVu Sans", SIGNS]
            .iter()
            .filter_map(|n| self.query(n, bold, italic))
            .find(|id| self.draws(*id, c))
            .and_then(|id| self.load(id));
        if found.is_none() {
            let groups = self.groups.get_or_insert_with(|| groups(&self.db));
            let near = groups.get(&(c as u32 >> 8)).map(Vec::as_slice).unwrap_or_default();
            let mut ids: Vec<_> = near
                .iter()
                .filter_map(|id| self.db.face(*id))
                .map(|f| {
                    let styled = u8::from((f.weight.0 >= 600) != bold) + u8::from((f.style != Style::Normal) != italic);
                    // Text fonts before fonts for screens of code.
                    (styled, f.monospaced, f.id)
                })
                .collect();
            ids.sort_by_key(|(s, m, _)| (*s, *m));
            let hit = ids.into_iter().map(|(.., id)| id).find(|id| self.draws(*id, c));
            found = hit.and_then(|id| self.load(id));
        }
        self.fallback.insert((c, bold, italic), found);
        found
    }
}

fn groups(db: &Database) -> HashMap<u32, Vec<fontdb::ID>> {
    let mut out: HashMap<u32, Vec<fontdb::ID>> = HashMap::new();
    for f in db.faces() {
        db.with_face_data(f.id, |data, index| {
            let Ok(font) = FontRef::from_index(data, index) else { return };
            for (c, _) in font.charmap().mappings() {
                let list = out.entry(c >> 8).or_default();
                if list.last() != Some(&f.id) {
                    list.push(f.id);
                }
            }
        });
    }
    out
}

fn same_file(a: &Source, b: &Source) -> bool {
    match (a, b) {
        (Source::File(a), Source::File(b)) => a == b,
        (Source::SharedFile(a, _), Source::SharedFile(b, _)) => a == b,
        (Source::Binary(a), Source::Binary(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

fn title_case(s: &str) -> String {
    let word = |w: &str| match w {
        "ui" | "ms" => w.to_uppercase(),
        _ => w[..1].to_uppercase() + &w[1..],
    };
    s.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

/// Characters of symbol fonts at their place in Unicode. Files store them as F000 to F0FF.
pub fn symbol(font: &str, c: char) -> Option<char> {
    let code = match c as u32 {
        n @ 0xF000..=0xF0FF => (n - 0xF000) as u8,
        n @ 0x20..=0xFF => n as u8,
        _ => return None,
    };
    let table: &[(u8, char)] = match font.to_ascii_lowercase().as_str() {
        "symbol" => SYMBOL,
        "wingdings" => WINGDINGS,
        "wingdings 2" => &[(0x50, '✓'), (0x51, '☐'), (0x52, '☑'), (0x53, '☒'), (0xA3, '☐'), (0x97, '●')],
        "wingdings 3" => &[(0x7D, '▶'), (0x84, '◀'), (0x70, '▲'), (0x71, '▼')],
        _ => return None,
    };
    table.iter().find(|(k, _)| *k == code).map(|(_, v)| *v)
}

const WINGDINGS: &[(u8, char)] = &[
    (0x28, '☎'),
    (0x2A, '✉'),
    (0x46, '☞'),
    (0x4A, '☺'),
    (0x4C, '☹'),
    (0x6C, '●'),
    (0x6D, '❍'),
    (0x6E, '■'),
    (0x6F, '□'),
    (0x71, '❑'),
    (0x72, '❒'),
    (0x75, '◆'),
    (0x76, '❖'),
    (0x77, '◆'),
    (0x9E, '·'),
    (0x9F, '•'),
    (0xA0, '▪'),
    (0xA7, '▪'),
    (0xA8, '◻'),
    (0xAB, '★'),
    (0xB2, '✧'),
    (0xD8, '➢'),
    (0xDF, '←'),
    (0xE0, '→'),
    (0xE1, '↑'),
    (0xE2, '↓'),
    (0xE8, '➔'),
    (0xF0, '⇨'),
    (0xFB, '✗'),
    (0xFC, '✓'),
    (0xFD, '☒'),
    (0xFE, '☑'),
];

const SYMBOL: &[(u8, char)] = &[
    (0x22, '∀'),
    (0x24, '∃'),
    (0x27, '∋'),
    (0x2A, '∗'),
    (0x2D, '−'),
    (0x40, '≅'),
    (0x41, 'Α'),
    (0x42, 'Β'),
    (0x43, 'Χ'),
    (0x44, 'Δ'),
    (0x45, 'Ε'),
    (0x46, 'Φ'),
    (0x47, 'Γ'),
    (0x48, 'Η'),
    (0x49, 'Ι'),
    (0x4B, 'Κ'),
    (0x4C, 'Λ'),
    (0x4D, 'Μ'),
    (0x4E, 'Ν'),
    (0x4F, 'Ο'),
    (0x50, 'Π'),
    (0x51, 'Θ'),
    (0x52, 'Ρ'),
    (0x53, 'Σ'),
    (0x54, 'Τ'),
    (0x55, 'Υ'),
    (0x57, 'Ω'),
    (0x58, 'Ξ'),
    (0x59, 'Ψ'),
    (0x5A, 'Ζ'),
    (0x5C, '∴'),
    (0x5E, '⊥'),
    (0x61, 'α'),
    (0x62, 'β'),
    (0x63, 'χ'),
    (0x64, 'δ'),
    (0x65, 'ε'),
    (0x66, 'φ'),
    (0x67, 'γ'),
    (0x68, 'η'),
    (0x69, 'ι'),
    (0x6A, 'ϕ'),
    (0x6B, 'κ'),
    (0x6C, 'λ'),
    (0x6D, 'μ'),
    (0x6E, 'ν'),
    (0x6F, 'ο'),
    (0x70, 'π'),
    (0x71, 'θ'),
    (0x72, 'ρ'),
    (0x73, 'σ'),
    (0x74, 'τ'),
    (0x75, 'υ'),
    (0x76, 'ϖ'),
    (0x77, 'ω'),
    (0x78, 'ξ'),
    (0x79, 'ψ'),
    (0x7A, 'ζ'),
    (0xA2, '′'),
    (0xA3, '≤'),
    (0xA5, '∞'),
    (0xAB, '↔'),
    (0xAC, '←'),
    (0xAD, '↑'),
    (0xAE, '→'),
    (0xAF, '↓'),
    (0xB0, '°'),
    (0xB1, '±'),
    (0xB2, '″'),
    (0xB3, '≥'),
    (0xB4, '×'),
    (0xB5, '∝'),
    (0xB6, '∂'),
    (0xB7, '•'),
    (0xB8, '÷'),
    (0xB9, '≠'),
    (0xBA, '≡'),
    (0xBB, '≈'),
    (0xBC, '…'),
    (0xC5, '⊕'),
    (0xC6, '∅'),
    (0xC7, '∩'),
    (0xC8, '∪'),
    (0xCC, '⊂'),
    (0xCD, '⊆'),
    (0xCE, '∈'),
    (0xCF, '∉'),
    (0xD0, '∠'),
    (0xD1, '∇'),
    (0xD5, '∏'),
    (0xD6, '√'),
    (0xD7, '⋅'),
    (0xD8, '¬'),
    (0xD9, '∧'),
    (0xDA, '∨'),
    (0xDB, '⇔'),
    (0xDC, '⇐'),
    (0xDD, '⇑'),
    (0xDE, '⇒'),
    (0xDF, '⇓'),
    (0xE0, '◊'),
    (0xE5, '∑'),
    (0xF2, '∫'),
];
