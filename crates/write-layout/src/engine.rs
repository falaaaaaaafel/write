//! Remembers how paragraphs and tables were laid out, so that only what changed is done again.
use crate::{
    fonts::Fonts,
    line::{ParaBox, Rules, break_lines},
    object::{Art, Drawing, Full},
    past::Past,
    shape::{Around, Kind, Object, PageValues, Shaped, shape},
    table::TableBox,
};
use rustc_hash::FxHashMap;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock},
};
use write_doc::{
    NoteKind, NoteRef, Notes, Sheet, Snapshot, above_notes,
    format::{CellText, Changed, Formats, ParaFormat, Rgb},
    model::{Block, Group, GroupKind, IdMap, NodeId, Para, Story},
    numbering::Label,
    read_aside,
    xml::El,
};

/// Everything about a document that layout looks up, for one moment.
pub struct Scene {
    pub snap: Arc<Snapshot>,
    pub formats: Arc<Formats>,
    pub labels: IdMap<Label>,
    /// The number each note reference shows, and the note itself with the part it is in.
    pub marks: HashMap<NoteRef, String>,
    pub notes: HashMap<NoteRef, (Arc<Group>, Arc<str>)>,
    /// What the text and its sections say about them.
    pub rules: Arc<Notes>,
    /// What stands above and below notes, for those that the file has its own for.
    pub aside: HashMap<(NoteKind, Aside), (Arc<Group>, Arc<str>)>,
}

/// What stands around notes on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Aside {
    /// The line above them.
    Line,
    /// The line above those that go on from the page before.
    Again,
    /// What stands below those that go on on the next page.
    Notice,
}

/// FN-04: the lines that Word draws when the file has none of its own. They are in the font of the document, but have
/// none of its spacing.
static LINES: LazyLock<[Vec<Block>; 2]> = LazyLock::new(|| {
    [(1, "separator"), (2, "continuationSeparator")].map(|(nth, what)| {
        let props = r#"<w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>
            <w:ind w:left="0" w:right="0" w:firstLine="0"/><w:jc w:val="left"/></w:pPr>"#;
        read_aside(&format!("<w:p>{props}<w:r><w:{what}/></w:r></w:p>"), ASIDE_AT + nth).expect("it is well-formed")
    })
});

/// FN-14: a table at the end of a note has an empty paragraph after it, even if the file has none.
static EMPTY: LazyLock<Vec<Block>> = LazyLock::new(|| read_aside("<w:p/>", ASIDE_AT).expect("it is well-formed"));

/// What has to be added at the end of a note.
pub(crate) fn ended(kids: &[Block]) -> &'static [Block] {
    if matches!(kids.last(), Some(Block::Group(g)) if g.kind == GroupKind::Table) { &EMPTY } else { &[] }
}

/// Where the names of the built-in paragraphs begin, past those of the text in shapes.
const ASIDE_AT: u32 = u32::MAX - 2;

/// Where a paragraph stands, as far as its look depends on that.
#[derive(Clone, Copy)]
pub struct Setting<'a> {
    pub part: &'a str,
    pub cell: Option<&'a Arc<CellText>>,
    /// Whether it is in a cell that does without the height of an empty last paragraph.
    pub hides_mark: bool,
    pub own_mark: Option<&'a str>,
    pub values: &'a PageValues,
    pub ink: Option<Rgb>,
    pub grid: Option<f32>,
    /// The layout rules of Word 2013 and later.
    pub modern: bool,
}

struct ParaEntry {
    para: Arc<Para>,
    cell: Option<Arc<CellText>>,
    label: Option<Label>,
    own_mark: Option<String>,
    marks: Vec<Option<String>>,
    /// Only for text that shows page numbers.
    values: Option<PageValues>,
    ink: Option<Rgb>,
    format: Arc<ParaFormat>,
    shaped: Arc<Shaped>,
    boxes: Vec<(f32, Option<f32>, Arc<ParaBox>)>,
}

struct TableEntry {
    group: Arc<Group>,
    width: f32,
    labels: Vec<(NodeId, Label)>,
    marks: Vec<(NoteRef, String)>,
    values: Option<PageValues>,
    own_mark: Option<String>,
    table: Arc<TableBox>,
}

pub struct Engine {
    pub fonts: Fonts,
    scene: Option<Arc<Scene>>,
    /// Definitions the cached results were made with.
    sheets: Option<[Arc<Sheet>; 3]>,
    paras: FxHashMap<(NodeId, i32), ParaEntry>,
    tables: IdMap<Vec<TableEntry>>,
    /// How many paragraphs to remember before looking which ones are gone.
    keep: usize,
    /// Set when something laid out shows a page number.
    pub(crate) paged: bool,
    /// How many tables the one that is being laid out is in.
    pub(crate) depth: usize,
    /// The page that each footnote was on last, where its number depends on that.
    note_pages: HashMap<NoteRef, usize>,
    /// What the last layout was made from.
    pub(crate) past: Option<Past>,
    /// Whether hidden letters show, and whether there were any so far.
    reveals: bool,
    hides: bool,
    /// Paragraphs shaped since the last start, to tell how much work was saved.
    pub shaped: usize,
}

impl Scene {
    /// `pages` tells the page that each footnote was on last, for numbers that begin anew on every page.
    pub fn new(snap: &Arc<Snapshot>, formats: Arc<Formats>, pages: &HashMap<NoteRef, usize>) -> Scene {
        let mut labels = IdMap::default();
        for s in &snap.stories {
            labels.extend(formats.labels(s));
        }
        let rules = snap.notes();
        let marks = rules.numbers(&|n| pages.get(n).copied());
        let (mut notes, mut aside) = (HashMap::new(), HashMap::new());
        // Those that the settings do not name are not used.
        let used = |kind: NoteKind| {
            let e = snap.settings.get(&format!("{}Pr", kind.name()));
            let ids = |e: &El| e.els().filter_map(|x| Some(x.attr("w:id")?.to_string())).collect();
            e.as_ref().map_or_else(HashSet::new, ids)
        };
        let used: [HashSet<String>; 2] = NoteKind::ALL.map(used);
        for s in &snap.stories {
            let part: Arc<str> = s.part.as_str().into();
            for b in &s.blocks {
                let Block::Group(g) = b else { continue };
                if let Some(note) = NoteRef::of_group(g) {
                    notes.entry(note).or_insert_with(|| (g.clone(), part.clone()));
                    continue;
                }
                let Some(kind) = NoteKind::of(&g.shell).filter(|_| g.kind == GroupKind::Note) else { continue };
                let id = g.attr("w:id").unwrap_or_default();
                let what = match above_notes(g).as_deref() {
                    Some("separator") => Aside::Line,
                    Some("continuationSeparator") => Aside::Again,
                    Some("continuationNotice") => Aside::Notice,
                    _ => continue,
                };
                if used[usize::from(kind == NoteKind::End)].contains(&id) {
                    aside.insert((kind, what), (g.clone(), part.clone()));
                }
            }
        }
        Scene { snap: snap.clone(), formats, labels, marks, notes, rules: Arc::new(rules), aside }
    }

    /// What stands above or below notes, with the part that it is in.
    pub fn around_notes(&self, kind: NoteKind, what: Aside) -> (&[Block], &str) {
        match (self.aside.get(&(kind, what)), kind, what) {
            (Some((g, part)), ..) => (&g.kids, part),
            (None, _, Aside::Notice) => (&[], ""),
            // Footnotes that go on have the same line as others.
            (None, NoteKind::End, Aside::Again) => (&LINES[1], ""),
            _ => (&LINES[0], ""),
        }
    }
}

impl Engine {
    pub fn new(fonts: Fonts) -> Self {
        Engine {
            fonts,
            scene: None,
            sheets: None,
            paras: FxHashMap::default(),
            tables: IdMap::default(),
            paged: false,
            depth: 0,
            past: None,
            note_pages: HashMap::new(),
            reveals: false,
            hides: false,
            keep: 0,
            shaped: 0,
        }
    }

    /// Shows hidden letters like all others, or leaves them out again. Tells whether the document has to
    /// be laid out again for that.
    pub fn reveal(&mut self, on: bool) -> bool {
        let anew = self.reveals != on && self.hides;
        self.reveals = on;
        if anew {
            self.paras.clear();
            self.tables.clear();
            self.past = None;
        }
        anew
    }

    /// Whether hidden letters show that are not on paper.
    pub fn reveals(&self) -> bool {
        self.reveals && self.hides
    }

    /// Another one, which has the fonts and the definitions of this one from now on.
    pub(crate) fn beside(&mut self) -> Engine {
        let fonts = std::mem::take(&mut self.fonts);
        Engine { scene: self.scene.clone(), sheets: self.sheets.clone(), ..Engine::new(fonts) }
    }

    pub(crate) fn scene(&self) -> Arc<Scene> {
        self.scene.clone().expect("a layout is running")
    }

    /// Gets ready for a new version of the document.
    pub(crate) fn start(&mut self, snap: &Arc<Snapshot>) -> Arc<Scene> {
        self.shaped = 0;
        let sheets = [snap.styles.clone(), snap.numbering.clone(), snap.settings.clone()];
        let same = self.sheets.as_ref().is_some_and(|s| s.iter().zip(&sheets).all(|(a, b)| Arc::ptr_eq(a, b)));
        let formats = match self.scene.clone() {
            Some(s) if same && Arc::ptr_eq(&s.snap.theme, &snap.theme) => s.formats.clone(),
            old => {
                let new = Arc::new(Formats::new(snap));
                match old.and_then(|s| new.changed_since(&s.formats)) {
                    Some(changed) => self.forget(&changed, &new),
                    None => {
                        self.paras.clear();
                        self.tables.clear();
                        self.past = None;
                    }
                }
                new
            }
        };
        self.sheets = Some(sheets);
        let scene = Arc::new(Scene::new(snap, formats, &self.note_pages));
        self.scene = Some(scene.clone());
        scene
    }

    /// Forgets all that was made with definitions that are not the same any more.
    fn forget(&mut self, changed: &Changed, now: &Formats) {
        let pages = |f: &Formats| (f.even_odd, f.mirrored, f.gutter_at_top, f.framed_margins);
        let kept = self.past.as_ref().is_some_and(|p| {
            let mut blocks = p.scene.snap.stories.iter().flat_map(|s| &s.blocks);
            pages(&p.scene.formats) == pages(now) && (changed.is_empty() || !blocks.any(|b| changed.in_block(b)))
        });
        if !kept {
            self.past = None;
        }
        if !changed.is_empty() {
            self.paras.retain(|_, e| !changed.in_para(&e.para));
            self.tables.retain(|_, all| {
                all.retain(|e| !changed.in_group(&e.group));
                !all.is_empty()
            });
        }
    }

    /// Sees on which pages the footnotes are now. Returns whether they have other numbers for that, so that the document
    /// has to be laid out again.
    pub(crate) fn renumber(&mut self) -> bool {
        let Some(past) = self.past.as_ref().filter(|p| p.scene.rules.by_page()) else { return false };
        let pages = past.done.iter().enumerate();
        self.note_pages = pages.flat_map(|(n, d)| d.draft.refs.iter().map(move |r| (r.clone(), n))).collect();
        past.scene.rules.numbers(&|n| self.note_pages.get(n).copied()) != past.scene.marks
    }

    /// Keeps a finished layout for the next one, and forgets paragraphs that have been deleted.
    pub(crate) fn finish(&mut self, past: Past) {
        if self.paras.len() + self.tables.len() > self.keep {
            fn add(b: &Block, live: &mut HashSet<NodeId>) {
                live.insert(b.id());
                if let Block::Group(g) = b {
                    g.kids.iter().for_each(|k| add(k, live));
                }
            }
            let mut live = HashSet::new();
            past.scene.snap.stories.iter().flat_map(|s| &s.blocks).for_each(|b| add(b, &mut live));
            self.paras.retain(|(id, _), _| live.contains(id));
            self.tables.retain(|id, _| live.contains(id));
            self.keep = 2 * (self.paras.len() + self.tables.len()) + 1000;
        }
        self.past = Some(past);
    }

    pub(crate) fn shaped(&mut self, p: &Arc<Para>, at: &Setting) -> (Arc<ParaFormat>, Arc<Shaped>) {
        let key = self.entry(p, at);
        let e = &self.paras[&key];
        (e.format.clone(), e.shaped.clone())
    }

    /// Makes sure that the paragraph is in the cache as it should look here.
    fn entry(&mut self, p: &Arc<Para>, at: &Setting) -> (NodeId, i32) {
        let scene = self.scene();
        let label = scene.labels.get(&p.id);
        // Most paragraphs look the same on every page. Only the others are kept once per page.
        for key in [(p.id, i32::MIN), (p.id, at.values.page)] {
            let Some(e) = self.paras.get_mut(&key) else { continue };
            let marks = || e.shaped.notes.iter().map(|(_, n)| scene.marks.get(n));
            if Arc::ptr_eq(&e.para, p)
                && e.label.as_ref() == label
                && e.own_mark.as_deref() == at.own_mark
                && e.ink == at.ink
                && e.values.as_ref().is_none_or(|v| v == at.values)
                && same_cell(e.cell.as_ref(), at.cell)
                && marks().eq(e.marks.iter().map(Option::as_ref))
            {
                self.paged |= e.values.is_some();
                return key;
            }
        }
        self.shaped += 1;
        let format = Arc::new(scene.formats.para(&p.props, at.cell.map(|c| &**c)));
        let around = Around {
            snap: &scene.snap,
            formats: &scene.formats,
            part: at.part,
            cell: at.cell.map(|c| &**c),
            label,
            marks: &scene.marks,
            own_mark: at.own_mark,
            values: at.values,
            ink: at.ink,
            reveal: self.reveals,
        };
        let mut shaped = shape(p, &format, &around, &mut self.fonts).expect("Write comes with fonts");
        self.fit_shapes(&mut shaped, at.values);
        let shaped = Arc::new(shaped);
        self.paged |= shaped.paged;
        self.hides |= shaped.hides;
        let key = (p.id, if shaped.paged { at.values.page } else { i32::MIN });
        let entry = ParaEntry {
            para: p.clone(),
            cell: at.cell.cloned(),
            label: label.cloned(),
            own_mark: at.own_mark.map(str::to_string),
            marks: shaped.notes.iter().map(|(_, n)| scene.marks.get(n).cloned()).collect(),
            values: shaped.paged.then(|| at.values.clone()),
            ink: at.ink,
            format,
            shaped,
            boxes: vec![],
        };
        self.paras.insert(key, entry);
        key
    }

    /// Gives shapes that stand in the text like a letter the size that their own text asks for.
    fn fit_shapes(&mut self, shaped: &mut Shaped, values: &PageValues) {
        let others = std::mem::take(&mut self.paged);
        for (n, o) in shaped.objects.iter_mut().enumerate() {
            let Object::Drawing(d) = o else { continue };
            let Art::Shape(s) = &d.art else { continue };
            let Some(t) = s.text.as_ref().filter(|t| t.full == Full::Grow) else { continue };
            let size = self.text_in(t, d.size, values).size;
            *d = Arc::new(Drawing { size, ..(**d).clone() });
            let own = shaped.clusters.iter_mut().filter(|c| c.kind == Kind::Object(n as u16));
            own.for_each(|c| c.width = size.0);
        }
        shaped.paged |= self.paged;
        self.paged |= others;
    }

    pub(crate) fn rules(&self, width: f32, at: &Setting) -> Rules {
        let f = &self.scene.as_ref().expect("a layout is running").formats;
        // LH-13: the grid is for text outside tables, unless the file says otherwise.
        let grid = if at.cell.is_some() && !f.grid_in_tables { None } else { at.grid };
        Rules { width, mode: f.mode, default_tab: f.default_tab, grid }
    }

    /// The paragraph broken into lines of `width`, with nothing in its way.
    pub(crate) fn para_box(&mut self, p: &Arc<Para>, width: f32, at: &Setting) -> Arc<ParaBox> {
        let rules = self.rules(width, at);
        let key = self.entry(p, at);
        let e = self.paras.get_mut(&key).expect("just made");
        if let Some((.., b)) = e.boxes.iter().find(|(w, g, _)| *w == width && *g == rules.grid) {
            return b.clone();
        }
        let (lines, height) = break_lines(&e.shaped, &e.format, rules, 0, None);
        let made = Arc::new(ParaBox {
            para: p.clone(),
            shaped: e.shaped.clone(),
            format: e.format.clone(),
            cell: e.cell.clone(),
            lines,
            width,
            height,
        });
        if e.boxes.len() >= 4 {
            e.boxes.remove(0);
        }
        e.boxes.push((width, rules.grid, made.clone()));
        made
    }

    pub(crate) fn cached_table(&mut self, t: &Arc<Group>, width: f32, at: &Setting) -> Option<Arc<TableBox>> {
        let scene = self.scene();
        let found = self.tables.get_mut(&t.id)?.iter_mut().find(|e| {
            Arc::ptr_eq(&e.group, t)
                && e.width == width
                && e.own_mark.as_deref() == at.own_mark
                && e.values.as_ref().is_none_or(|v| v == at.values)
                && e.labels.iter().all(|(id, l)| scene.labels.get(id) == Some(l))
                && e.marks.iter().all(|(n, m)| scene.marks.get(n) == Some(m))
        })?;
        self.paged |= found.values.is_some();
        Some(found.table.clone())
    }

    pub(crate) fn keep_table(&mut self, t: &Arc<Group>, width: f32, at: &Setting, table: &Arc<TableBox>) {
        let scene = self.scene();
        let (mut labels, mut marks, mut paged) = (vec![], vec![], false);
        for b in &t.kids {
            b.each_para(&mut |p| {
                if let Some(l) = scene.labels.get(&p.id) {
                    labels.push((p.id, l.clone()));
                }
                // The other one may be from before a page number was put in or taken out.
                let keys = [(p.id, i32::MIN), (p.id, at.values.page)];
                let seen = keys.iter().filter_map(|k| self.paras.get(k)).find(|e| Arc::ptr_eq(&e.para, p));
                if let Some(e) = seen {
                    paged |= e.values.is_some();
                    let notes =
                        e.shaped.notes.iter().filter_map(|(_, n)| Some((n.clone(), scene.marks.get(n)?.clone())));
                    marks.extend(notes);
                }
            });
        }
        let entry = TableEntry {
            group: t.clone(),
            width,
            labels,
            marks,
            values: paged.then(|| at.values.clone()),
            own_mark: at.own_mark.map(str::to_string),
            table: table.clone(),
        };
        let list = self.tables.entry(t.id).or_default();
        let page = at.values.page;
        // A table in another is laid out for several widths, each of which is asked for again.
        let old = |e: &TableEntry| e.width == width && e.values.as_ref().is_some_and(|v| v.page == page);
        list.retain(|e| Arc::ptr_eq(&e.group, t) && !old(e));
        if list.len() >= 6 && !paged {
            list.remove(0);
        }
        list.push(entry);
    }

    /// Adds the numbers and bullets of text that is not in one of the document's own parts.
    pub(crate) fn label_aside(&mut self, blocks: &[Block], part: &str) {
        let scene = self.scene();
        let story = Story { part: part.into(), blocks: blocks.to_vec() };
        let labels = scene.formats.labels(&story);
        if labels.iter().any(|(id, l)| scene.labels.get(id) != Some(l)) {
            let mut all = scene.labels.clone();
            all.extend(labels);
            self.scene = Some(Arc::new(Scene {
                snap: scene.snap.clone(),
                formats: scene.formats.clone(),
                labels: all,
                marks: scene.marks.clone(),
                notes: scene.notes.clone(),
                rules: scene.rules.clone(),
                aside: scene.aside.clone(),
            }));
        }
    }
}

fn same_cell(a: Option<&Arc<CellText>>, b: Option<&Arc<CellText>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
        _ => false,
    }
}
