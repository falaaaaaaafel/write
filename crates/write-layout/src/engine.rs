//! Remembers how paragraphs and tables were laid out, so that only what changed is done again.
use crate::{
    fonts::Fonts,
    line::{ParaBox, Rules, break_lines},
    object::{Art, Drawing, Full},
    past::Past,
    shape::{Around, Kind, NoteRef, Object, PageValues, Shaped, shape},
    table::TableBox,
};
use rustc_hash::FxHashMap;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use write_doc::{
    Sheet, Snapshot,
    format::{CellText, Changed, Formats, ParaFormat, Rgb},
    model::{Block, Group, GroupKind, IdMap, NodeId, Para, Story},
    numbering::{Label, number},
};

/// Everything about a document that layout looks up, for one moment.
pub struct Scene {
    pub snap: Arc<Snapshot>,
    pub formats: Arc<Formats>,
    pub labels: IdMap<Label>,
    /// The number each note reference shows, and the note itself with the part it is in.
    pub marks: HashMap<NoteRef, String>,
    pub notes: HashMap<NoteRef, (Arc<Group>, Arc<str>)>,
    /// References to endnotes in the order they appear.
    pub endnotes: Vec<NoteRef>,
    /// The paragraphs that draw the line above footnotes, endnotes, and continued notes.
    pub separators: [Option<(Arc<Group>, Arc<str>)>; 3],
}

/// Where a paragraph stands, as far as its look depends on that.
#[derive(Clone, Copy)]
pub struct Setting<'a> {
    pub part: &'a str,
    pub cell: Option<&'a Arc<CellText>>,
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
    /// What the last layout was made from.
    pub(crate) past: Option<Past>,
    /// Whether hidden letters show, and whether there were any so far.
    reveals: bool,
    hides: bool,
    /// Paragraphs shaped since the last start, to tell how much work was saved.
    pub shaped: usize,
}

/// The notes a paragraph refers to, and whether they are numbered. A mark of the writer's own
/// follows as text and takes no number.
pub(crate) fn notes_in(p: &Para) -> impl Iterator<Item = (NoteRef, bool)> {
    p.runs.iter().filter_map(|r| {
        let o = r.obj.as_ref()?;
        let endnote = match o.name() {
            "w:footnoteReference" => false,
            "w:endnoteReference" => true,
            _ => return None,
        };
        let el = o.el()?;
        let own = el.attr("w:customMarkFollows").is_some_and(|v| !matches!(v, "0" | "false"));
        Some((NoteRef { endnote, id: el.attr("w:id").unwrap_or("").into() }, !own))
    })
}

/// Numbers all notes in the order in which the text refers to them.
fn number_notes(snap: &Snapshot) -> (HashMap<NoteRef, String>, Vec<NoteRef>) {
    let (mut marks, mut ends) = (HashMap::new(), Vec::new());
    let style = |kind: &str, base: &str| {
        let e = snap.settings.get(kind);
        let get = |n: &str| e.as_ref().and_then(|e| e.get(n)?.val().map(str::to_string));
        (get("w:numFmt").unwrap_or_else(|| base.into()), get("w:numStart").and_then(|n| n.parse().ok()).unwrap_or(1))
    };
    let (foot, end) = (style("footnotePr", "decimal"), style("endnotePr", "lowerRoman"));
    let (mut f, mut e) = (foot.1, end.1);
    for p in snap.body().paras() {
        for (note, numbered) in notes_in(p) {
            if note.endnote {
                ends.push(note.clone());
            }
            if !numbered {
                continue;
            }
            let (n, format) = if note.endnote { (&mut e, &end.0) } else { (&mut f, &foot.0) };
            marks.insert(note, number(*n, format));
            *n += 1;
        }
    }
    (marks, ends)
}

impl Scene {
    pub fn new(snap: &Arc<Snapshot>, formats: Arc<Formats>) -> Scene {
        let mut labels = IdMap::default();
        for s in &snap.stories {
            labels.extend(formats.labels(s));
        }
        let (marks, endnotes) = number_notes(snap);
        let mut notes = HashMap::new();
        let mut separators = [None, None, None];
        for s in &snap.stories {
            let part: Arc<str> = s.part.as_str().into();
            for b in &s.blocks {
                let Block::Group(g) = b else { continue };
                if g.kind != GroupKind::Note || !g.shell.ends_with("note") {
                    continue;
                }
                let endnote = g.shell == "w:endnote";
                match g.attr("w:type").as_deref() {
                    Some("separator") => separators[usize::from(endnote)] = Some((g.clone(), part.clone())),
                    Some("continuationSeparator") if !endnote => separators[2] = Some((g.clone(), part.clone())),
                    Some("continuationSeparator" | "continuationNotice") => {}
                    _ => {
                        let id = g.attr("w:id").unwrap_or_default();
                        notes.insert(NoteRef { endnote, id }, (g.clone(), part.clone()));
                    }
                }
            }
        }
        Scene { snap: snap.clone(), formats, labels, marks, notes, endnotes, separators }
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
        let scene = Arc::new(Scene::new(snap, formats));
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
        // LH-13: the grid is for text outside tables.
        let grid = if at.cell.is_some() { None } else { at.grid };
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
                endnotes: scene.endnotes.clone(),
                separators: scene.separators.clone(),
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
