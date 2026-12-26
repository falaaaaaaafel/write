//! Finds the font to use for each character and knows how tall its lines are.
use crate::{
    object::Step,
    rtl::{self, RtlScript},
};
use fontdb::{Database, Family, Query, Source, Stretch, Style, Weight};
use skrifa::{
    FontRef, MetadataProvider,
    instance::{LocationRef, Size},
    outline::{DrawSettings, OutlinePen},
    raw::TableProvider,
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, OnceLock},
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

/// Collects the outline of a letter in parts of the font size.
struct Pen(Vec<Step>, f32);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(Step::Move(x / self.1, y / self.1));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(Step::Line(x / self.1, y / self.1));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        let k = self.1;
        self.0.push(Step::Quad(a / k, b / k, x / k, y / k));
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        let k = self.1;
        self.0.push(Step::Cubic(a / k, b / k, c / k, d / k, x / k, y / k));
    }
    fn close(&mut self) {
        self.0.push(Step::Close);
    }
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
        // The code pages for Japanese, Chinese and Korean.
        if font.os2().is_ok_and(|o| o.ul_code_page_range_1().is_some_and(|c| c & 0x3E_0000 != 0)) {
            (up, down) = roomy((up, down));
            gap = 0.0;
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
    /// The shape of a letter in parts of the font size, with up as positive.
    pub fn outline(&self, glyph: u32) -> Vec<Step> {
        let mut pen = Pen(Vec::new(), self.upem);
        let font = FontRef::from_index(&self.data, self.index).ok();
        if let Some(g) = font.and_then(|f| f.outline_glyphs().get(skrifa::GlyphId::new(glyph))) {
            let _ = g.draw(DrawSettings::unhinted(Size::unscaled(), LocationRef::default()), &mut pen);
        }
        pen.0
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
    ("arial black", &["Arimo Black CF"]),
    ("comic sans ms", &["Comic Relief CF", "Comic Relief", "Comic Neue"]),
    ("arial rounded mt", &["Liberation Sans"]),
    ("arial mt", &["Liberation Sans"]),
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

/// The same for fonts for Chinese, Japanese and Korean, under all their names.
const EAST: &[(&[&str], f32, f32)] = &[
    (&["ms mincho", "ms pmincho", "ms gothic", "ms pgothic", "ms ui gothic"], 0.859, 0.141),
    (&["ＭＳ 明朝", "ＭＳ Ｐ明朝", "ＭＳ ゴシック", "ＭＳ Ｐゴシック"], 0.859, 0.141),
    (&["simsun", "nsimsun", "simhei", "kaiti", "kaiti_gb2312", "fangsong", "fangsong_gb2312"], 0.859, 0.141),
    (&["宋体", "新宋体", "黑体", "楷体", "楷体_gb2312", "仿宋", "仿宋_gb2312"], 0.859, 0.141),
    (&["batang", "batangche", "gulim", "gulimche", "dotum", "dotumche", "gungsuh"], 0.858, 0.142),
    (&["바탕", "바탕체", "굴림", "굴림체", "돋움", "돋움체", "궁서"], 0.858, 0.142),
    (&["pmingliu", "mingliu", "dfkai-sb", "新細明體", "細明體", "標楷體"], 0.801, 0.199),
    (&["microsoft yahei", "microsoft yahei ui", "微软雅黑"], 1.058, 0.262),
    (&["microsoft jhenghei", "microsoft jhenghei ui", "微軟正黑體"], 1.076, 0.254),
    (&["malgun gothic", "맑은 고딕"], 1.088, 0.242),
    (&["dengxian", "等线"], 0.810, 0.232),
    (&["yu gothic", "yu gothic light", "yu gothic ui", "游ゴシック", "游ゴシック light"], 0.985, 0.302),
    (&["yu mincho", "yu mincho light", "游明朝", "游明朝 light"], 1.003, 0.284),
    (&["meiryo", "meiryo ui", "メイリオ"], 1.060, 0.440),
];

/// LH-06: Word makes lines in those fonts higher by this part of their height, half of it above the letters.
const EAST_ROOM: f32 = 0.3;

fn roomy((up, down): (f32, f32)) -> (f32, f32) {
    let half = (up + down) * EAST_ROOM / 2.0;
    (up + half, down + half)
}

/// How tall lines of a font are that is known only by name.
pub fn heights(name: &str) -> Option<(f32, f32)> {
    let name = name.trim();
    let is = |n: &&str| n.eq_ignore_ascii_case(name);
    let known = HEIGHTS.iter().find(|(n, ..)| is(n)).map(|(_, up, down)| (*up, *down));
    known.or_else(|| EAST.iter().find(|(all, ..)| all.iter().any(&is)).map(|(_, up, down)| roomy((*up, *down))))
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

pub(crate) fn is_serif(name: &str) -> bool {
    SERIFS.iter().any(|s| name.contains(s))
}

/// GB-06: the family of a font whose name also tells its weight or slant, such as Arial Bold, and whether it is bold and
/// italic because of that.
fn family(mut name: &str) -> (&str, bool, bool) {
    let (mut bold, mut italic) = (false, false);
    const PLAIN: [&str; 4] = ["regular", "light", "medium", "book"];
    const BOLD: [&str; 6] = ["semibold", "demibold", "extrabold", "bold", "black", "heavy"];
    const ITALIC: [&str; 2] = ["italic", "oblique"];
    let is_gap = |c: char| matches!(c, ' ' | '-' | ',');
    'again: loop {
        for (words, is_bold, is_italic) in [(&PLAIN[..], false, false), (&BOLD, true, false), (&ITALIC, false, true)] {
            // Some write `BoldItalic` as one word.
            let ends = |l: &&str| l.ends_with(is_gap) || (is_italic && l.ends_with("bold"));
            let left = words.iter().find_map(|w| name.strip_suffix(w).filter(ends));
            if let Some(left) = left.map(|l| l.trim_end_matches(is_gap)).filter(|l| !l.is_empty()) {
                (name, bold, italic) = (left, bold | is_bold, italic | is_italic);
                continue 'again;
            }
        }
        return (name, bold, italic);
    }
}

/// A font that words of a script are to be in, and whether they are to be bold and italic.
type Asked = (Arc<str>, RtlScript, bool, bool);

/// All fonts on this computer and those that come with Write.
#[derive(Clone, Default)]
pub struct Fonts {
    db: Database,
    /// Those that came with Write.
    own: HashSet<fontdb::ID>,
    faces: Vec<Arc<Face>>,
    loaded: HashMap<fontdb::ID, FaceId>,
    files: HashMap<fontdb::ID, Arc<Vec<u8>>>,
    named: HashMap<(Arc<str>, bool, bool), FaceId>,
    fallback: HashMap<(char, bool, bool), Option<FaceId>>,
    /// The faces to try for words of a right-to-left script, by the font asked for.
    words: HashMap<Asked, Arc<[FaceId]>>,
    /// Fonts by the groups of 256 characters that they have any of.
    groups: Option<HashMap<u32, Vec<fontdb::ID>>>,
}

impl Fonts {
    /// Loads the fonts in `bundled` and, if asked, those installed on this computer.
    pub fn new(bundled: &Path, system: bool) -> Self {
        let mut db = Database::new();
        // Always in the same order, so that a letter that several of them have is drawn the same everywhere.
        let mut files: Vec<_> = std::fs::read_dir(bundled).into_iter().flatten().flatten().map(|f| f.path()).collect();
        files.sort();
        for f in files.iter().filter(|f| f.extension().is_some_and(|e| e == "ttf" || e == "otf")) {
            // One that can't be read is as good as not there.
            let _ = db.load_font_file(f);
        }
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
            words: HashMap::new(),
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

    /// The fonts to choose from: those on this computer, the familiar ones for which there is a stand-in, and those of
    /// Write for right-to-left text. The stand-ins are not offered, as other programs do not know them.
    pub fn families(&self) -> Vec<String> {
        let installed = self.db.faces().filter(|f| !self.own.contains(&f.id));
        let mut v: Vec<String> =
            installed.filter_map(|f| f.families.first().map(|f| f.0.clone())).filter(|n| !n.starts_with('.')).collect();
        v.extend(rtl::OFFERED.iter().filter(|n| self.drawn_with(n).is_some()).map(|n| n.to_string()));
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
        let name = name.trim();
        let lower = name.to_ascii_lowercase();
        let like = |name: &str, bold: bool, italic: bool| {
            let stand_ins = STAND_INS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or(&[][..], |(_, s)| *s);
            std::iter::once(&name).chain(stand_ins).find_map(|n| self.query(n, bold, italic))
        };
        let (family, bolder, slanted) = family(&lower);
        let (b, i) = (bold || bolder, italic || slanted);
        let kind = if is_serif(&lower) { "Liberation Serif" } else { "Carlito" };
        let found = like(name, bold, italic)
            .or_else(|| like(&name[..family.len()], b, i))
            .or_else(|| [kind, "Liberation Sans", "DejaVu Sans"].iter().find_map(|n| self.query(n, b, i)));
        let id = found.or_else(|| self.db.faces().next().map(|f| f.id)).and_then(|id| self.load(id))?;
        self.named.insert(key, id);
        Some(id)
    }

    /// The faces to try for words of a right-to-left script in this font, best first (RL-02).
    pub fn for_words(&mut self, name: &Arc<str>, script: RtlScript, bold: bool, italic: bool) -> Arc<[FaceId]> {
        let key = (name.clone(), script, bold, italic);
        if let Some(faces) = self.words.get(&key) {
            return faces.clone();
        }
        let lower = name.trim().to_ascii_lowercase();
        let (family, bolder, slanted) = family(&lower);
        let (b, i) = (bold || bolder, italic || slanted);
        let mut names = vec![family];
        match rtl::stand_in(family, script) {
            Some(like) => names.push(like),
            // Those for its other letters have the digits and signs that belong with them.
            None => names.extend(STAND_INS.iter().filter(|(n, _)| *n == family).flat_map(|(_, s)| *s)),
        }
        names.extend_from_slice(&rtl::usual(family, script));
        // Few slanted fonts have these letters, and the shape matters more than the slant.
        let both = names.into_iter().flat_map(|n| [(n, i), (n, false)]);
        let mut ids: Vec<_> = self.query(name.trim(), bold, italic).into_iter().collect();
        ids.extend(both.filter_map(|(n, i)| self.query(n, b, i)));
        let mut faces: Vec<FaceId> = ids.into_iter().filter_map(|id| self.load(id)).collect();
        let mut seen = HashSet::new();
        faces.retain(|f| seen.insert(*f));
        let faces: Arc<[FaceId]> = faces.into();
        self.words.insert(key, faces.clone());
        faces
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
                    let foreign = RtlScript::of(c).is_none() && f.families.iter().any(|(n, _)| rtl::is_for_them(n));
                    // Text fonts before fonts for screens of code.
                    (foreign, styled, f.monospaced, f.id)
                })
                .collect();
            ids.sort_by_key(|(f, s, m, _)| (*f, *s, *m));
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
        "ui" | "ms" | "mt" => w.to_uppercase(),
        _ => w[..1].to_uppercase() + &w[1..],
    };
    s.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

/// Characters of symbol fonts at their place in Unicode. Files store them as F000 to F0FF.
pub fn symbol(font: &str, c: char) -> Option<char> {
    let code = match c as u32 {
        n @ 0xF000..=0xF0FF => n - 0xF000,
        n @ 0x20..=0xFF => n,
        _ => return None,
    };
    static ALL: OnceLock<HashMap<String, HashMap<u32, char>>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let text = include_str!("../../../assets/symbols/symbols.txt");
        let number = |s: &str| u32::from_str_radix(s, 16).ok();
        let one = |line: &str| line.split_once(' ').and_then(|(k, v)| Some((number(k)?, char::from_u32(number(v)?)?)));
        let fonts = text.split("\n= ").skip(1).filter_map(|s| s.split_once('\n'));
        fonts.map(|(name, codes)| (name.to_ascii_lowercase(), codes.lines().filter_map(one).collect())).collect()
    });
    all.get(font.trim().to_ascii_lowercase().as_str())?.get(&code).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_tell_a_weight() {
        for (name, of) in [
            ("arial bold", ("arial", true, false)),
            ("times new roman bold italic", ("times new roman", true, true)),
            ("calibri,italic", ("calibri", false, true)),
            ("minionpro-bolditalic", ("minionpro", true, true)),
            ("times new roman", ("times new roman", false, false)),
            ("bold", ("bold", false, false)),
            ("newbold", ("newbold", false, false)),
        ] {
            assert_eq!(family(name), of, "{name}");
        }
    }

    #[test]
    fn symbols_are_found_at_their_place() {
        let of = |font: &str, code: u32| symbol(font, char::from_u32(code).unwrap());
        assert_eq!(of("Webdings", 0xF063), Some('⬜'));
        assert_eq!(of("Wingdings", 0xD8), Some('⮚'));
        assert_eq!(of("wingdings 2", 0xF0A3), Some('□'));
        assert_eq!(of("Symbol", 0xF061), Some('α'));
        assert_eq!(of("Symbol", 0xF0F0), None);
        assert_eq!(of("Arial", 0x61), None);
    }
}
