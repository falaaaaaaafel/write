//! An open document: reading it, keeping the model current, undo, and saving.
use crate::{
    Error, Result,
    model::*,
    package::{Package, Rel, part_bytes},
    store::{self, Ids},
    template::Paper,
    theme::Theme,
    xml::{El, parse_fragment, parse_part},
};
use loro::{ContainerID, ContainerTrait, LoroDoc, LoroMap, LoroTree, LoroValue, Subscription, TreeID, TreeParentId};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

/// Everything layout and the interface need, frozen at one moment. Cheap to clone and to compare:
/// parts that did not change are the same allocation as before.
#[derive(Clone, Debug)]
pub struct Snapshot {
    /// The body first, then headers, footers and notes.
    pub stories: Vec<Arc<Story>>,
    pub styles: Arc<Sheet>,
    pub numbering: Arc<Sheet>,
    pub settings: Arc<Sheet>,
    pub theme: Arc<Theme>,
    /// Links from the body to headers, images and web addresses.
    pub rels: Arc<HashMap<String, Vec<Rel>>>,
}

impl Snapshot {
    pub fn body(&self) -> &Arc<Story> {
        &self.stories[0]
    }
    pub(crate) fn sheets(&self) -> [Arc<Sheet>; 3] {
        [self.styles.clone(), self.numbering.clone(), self.settings.clone()]
    }
    pub fn story(&self, part: &str) -> Option<&Arc<Story>> {
        self.stories.iter().find(|s| s.part == part)
    }
    /// The link with this id, as seen from `part`.
    pub fn rel(&self, part: &str, id: &str) -> Option<&Rel> {
        self.rels.get(part)?.iter().find(|r| r.id == id)
    }
}

/// A part that is a list of definitions, such as styles: each entry has a key and its XML.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sheet {
    pub entries: Vec<(String, Arc<str>)>,
}

impl Sheet {
    pub fn get(&self, key: &str) -> Option<El> {
        self.entries.iter().find(|(k, _)| k == key).and_then(|(_, x)| parse_fragment(x).ok())
    }
}

/// Start and end of a part, around the content that is edited.
struct Frame {
    part: String,
    head: String,
    tail: String,
}

struct StoryStore {
    frame: Frame,
    tree: LoroTree,
    /// The part's text as opened, with the place and content of every node in it.
    source: Arc<str>,
    origin: HashMap<NodeId, (std::ops::Range<usize>, Block)>,
    /// The top level nodes as opened, in order.
    roots: Vec<NodeId>,
}

struct SheetStore {
    frame: Frame,
    map: LoroMap,
    /// Entries as opened, in file order.
    origin: Vec<(String, Arc<str>)>,
    /// Whether the package had this part in a form we could read.
    readable: bool,
}

#[derive(Default)]
struct Changes {
    nodes: HashSet<ContainerID>,
    shape: bool,
    sheets: bool,
}

pub struct Document {
    pub(crate) package: Package,
    pub(crate) store: LoroDoc,
    pub(crate) history: crate::edit::History,
    stories: Vec<StoryStore>,
    sheets: Vec<SheetStore>,
    snapshot: Arc<Snapshot>,
    rels: Arc<HashMap<String, Vec<Rel>>>,
    paras: HashMap<NodeId, Arc<Para>>,
    /// Which paragraph a text or property container belongs to.
    owner: HashMap<ContainerID, NodeId>,
    ids: Ids,
    changes: Arc<Mutex<Changes>>,
    _subscription: Subscription,
}

/// The parts edited as lists of definitions, by relationship kind.
const SHEETS: [&str; 3] = ["styles", "numbering", "settings"];

impl Document {
    pub fn open(bytes: &[u8]) -> Result<Self> {
        Self::from_package(Package::read(bytes)?)
    }

    /// An empty document.
    pub fn new(paper: Paper) -> Self {
        crate::template::blank(paper).and_then(Self::from_package).expect("the built-in template is valid")
    }

    fn from_package(package: Package) -> Result<Self> {
        let main = package.main_part()?;
        let store = store::new_doc();
        let links = package.rels(&main);

        let mut ids = Ids::default();
        let mut stories = vec![read_story(&package, &store, &main, Some("w:body"), 0, &mut ids)?];
        for kind in ["header", "footer", "footnotes", "endnotes", "comments"] {
            for r in links.iter().filter(|r| r.kind == kind && !r.external) {
                // A damaged header must not keep the body from opening. Its part is saved unchanged.
                if !stories.iter().any(|s: &StoryStore| s.frame.part == r.target)
                    && let Ok(s) = read_story(&package, &store, &r.target, None, stories.len(), &mut ids)
                {
                    stories.push(s);
                }
            }
        }
        let mut sheets = Vec::new();
        for kind in SHEETS {
            let part = links.iter().find(|r| r.kind == kind).map(|r| r.target.clone());
            sheets.push(read_sheet(&package, &store, kind, part)?);
        }
        store.commit();

        let changes = Arc::new(Mutex::new(Changes::default()));
        let sink = changes.clone();
        let subscription = store.subscribe_root(Arc::new(move |e| {
            let mut c = sink.lock().expect("no code panics while holding this lock");
            for d in &e.events {
                match &d.diff {
                    loro::event::Diff::Tree(_) => c.shape = true,
                    _ if d.path.len() == 1 => c.sheets = true,
                    _ => {
                        c.nodes.insert(d.target.clone());
                    }
                }
            }
        }));
        let empty = Snapshot {
            stories: vec![],
            styles: Arc::default(),
            numbering: Arc::default(),
            settings: Arc::default(),
            theme: Arc::new(Theme::read(&package, &main)),
            rels: Arc::default(),
        };
        let mut doc = Document {
            store,
            history: Default::default(),
            rels: Arc::new(all_links(&package, &stories)),
            package,
            stories,
            sheets,
            snapshot: Arc::new(empty),
            paras: HashMap::new(),
            owner: HashMap::new(),
            ids,
            changes,
            _subscription: subscription,
        };
        doc.rebuild(true, true)?;
        // Remember what every node looked like, to recognise later which ones changed.
        let first = doc.snapshot.clone();
        for (s, snap) in doc.stories.iter_mut().zip(&first.stories) {
            for b in &snap.blocks {
                remember(b, &mut s.origin);
            }
        }
        Ok(doc)
    }

    /// The current content. The same allocation is returned until something changes.
    pub fn snapshot(&self) -> &Arc<Snapshot> {
        &self.snapshot
    }

    pub fn package(&self) -> &Package {
        &self.package
    }

    /// Makes pending edits one undo step and brings the snapshot up to date.
    pub(crate) fn commit(&mut self) -> Result<()> {
        self.store.commit();
        self.refresh()
    }

    pub(crate) fn refresh(&mut self) -> Result<()> {
        let c = std::mem::take(&mut *self.changes.lock().expect("no code panics while holding this lock"));
        let (mut shape, mut touched) = (c.shape, HashSet::new());
        for id in c.nodes {
            match self.owner.get(&id) {
                Some(n) => {
                    self.paras.remove(n);
                    touched.insert(*n);
                }
                // Tables, page setup, or containers that undo created anew.
                None => shape = true,
            }
        }
        if shape {
            return self.rebuild(true, c.sheets);
        }
        // The usual case while typing: put the new paragraphs in place of the old ones.
        let mut stories = self.snapshot.stories.clone();
        let mut places = HashSet::new();
        for id in &touched {
            let (story, at) = self.ids.place(*id).ok_or_else(|| Error::Edit("a node is missing".into()))?;
            self.paras.insert(*id, Arc::new(store::read_para(&self.stories[story].tree, at, *id)?));
            places.insert(story);
        }
        for at in places {
            if let Some(blocks) = replace(&stories[at].blocks, &touched, &self.paras) {
                stories[at] = Arc::new(Story { part: stories[at].part.clone(), blocks });
            }
        }
        if !touched.is_empty() || c.sheets {
            self.publish(stories, c.sheets);
        }
        Ok(())
    }

    fn rebuild(&mut self, shape: bool, sheets: bool) -> Result<()> {
        if shape {
            self.owner.clear();
        }
        let (paras, owner) = (&mut self.paras, &mut self.owner);
        let mut stories = Vec::new();
        for (i, s) in self.stories.iter().enumerate() {
            let mut fetch = |at: TreeID, id: NodeId| -> Result<Arc<Para>> {
                if shape {
                    owner.insert(s.tree.get_meta(at)?.id(), id);
                    owner.insert(store::text_of(&s.tree, at)?.id(), id);
                }
                if let Some(p) = paras.get(&id) {
                    return Ok(p.clone());
                }
                let p = Arc::new(store::read_para(&s.tree, at, id)?);
                paras.insert(id, p.clone());
                Ok(p)
            };
            let mut blocks = Vec::new();
            for at in s.tree.children(TreeParentId::Root).unwrap_or_default() {
                blocks.push(store::read_block(&s.tree, i, at, &mut self.ids, &mut fetch)?);
            }
            // Keep what is equal as the same allocation, so that others can tell quickly.
            if let Some(old) = self.snapshot.stories.get(i) {
                let known: HashMap<NodeId, &Block> = old.blocks.iter().map(|b| (b.id(), b)).collect();
                for b in &mut blocks {
                    if let Some(o) = known.get(&b.id()).filter(|o| **o == b) {
                        *b = (*o).clone();
                    }
                }
            }
            let story = Story { part: s.frame.part.clone(), blocks };
            stories.push(match self.snapshot.stories.get(i) {
                Some(old) if **old == story => old.clone(),
                _ => Arc::new(story),
            });
        }
        self.publish(stories, sheets);
        Ok(())
    }

    fn publish(&mut self, stories: Vec<Arc<Story>>, sheets: bool) {
        let old = &self.snapshot;
        let sheet = |i: usize, old: &Arc<Sheet>| if sheets { Arc::new(self.sheets[i].read()) } else { old.clone() };
        self.snapshot = Arc::new(Snapshot {
            stories,
            styles: sheet(0, &old.styles),
            numbering: sheet(1, &old.numbering),
            settings: sheet(2, &old.settings),
            theme: old.theme.clone(),
            rels: self.rels.clone(),
        });
    }

    /// Changes the package itself, such as adding a picture. Undo does not remove what is added
    /// here; it only removes the use of it.
    pub(crate) fn change_package<T>(&mut self, f: impl FnOnce(&mut Package) -> Result<T>) -> Result<T> {
        let out = f(&mut self.package)?;
        self.rels = Arc::new(all_links(&self.package, &self.stories));
        Ok(out)
    }

    /// The store node behind an id.
    pub(crate) fn node(&self, id: NodeId) -> Result<(LoroTree, TreeID)> {
        let (story, at) =
            self.ids.place(id).ok_or_else(|| Error::Edit("that part of the document no longer exists".into()))?;
        Ok((self.stories[story].tree.clone(), at))
    }
    /// Names a node made during an edit, next to one that is known.
    pub(crate) fn name_beside(&mut self, id: NodeId, at: TreeID) -> NodeId {
        let story = self.ids.place(id).map_or(0, |p| p.0);
        self.ids.name(story, at)
    }
    pub(crate) fn part_of(&self, id: NodeId) -> Option<String> {
        self.ids.place(id).map(|(story, _)| self.stories[story].frame.part.clone())
    }

    /// Changes the document until it reads as `want`.
    pub(crate) fn restore(&mut self, want: &[Arc<Story>], sheets: &[Arc<Sheet>; 3]) -> Result<()> {
        let now = self.snapshot.clone();
        for (i, (now, want)) in now.stories.iter().zip(want).enumerate() {
            if !Arc::ptr_eq(now, want) {
                let tree = self.stories[i].tree.clone();
                store::morph(&tree, i, TreeParentId::Root, &now.blocks, &want.blocks, &mut self.ids)?;
            }
        }
        for (i, (now, want)) in now.sheets().into_iter().zip(sheets).enumerate() {
            let old: HashMap<&str, &str> = now.entries.iter().map(|(k, x)| (k.as_str(), &**x)).collect();
            for (k, x) in want.entries.iter().filter(|(k, x)| old.get(k.as_str()) != Some(&&**x)) {
                self.sheets[i].map.insert(k, &**x)?;
            }
            for k in old.keys().filter(|k| !want.entries.iter().any(|(w, _)| w == *k)) {
                self.sheets[i].map.delete(k)?;
            }
        }
        self.commit()
    }

    /// Replaces, adds or (with `None`) removes one definition, such as a style.
    pub(crate) fn set_entry(&mut self, sheet: &str, key: &str, xml: Option<&str>) -> Result<()> {
        let map = &self.sheets[SHEETS.iter().position(|s| *s == sheet).expect("sheet names are fixed")].map;
        match xml {
            Some(x) => map.insert(key, x)?,
            None => map.delete(key)?,
        }
        Ok(())
    }

    /// Writes a `.docx`. Whatever was not edited keeps its original bytes.
    pub fn save(&self) -> Result<Vec<u8>> {
        self.write(false)
    }

    /// Like [`Self::save`], but writes every paragraph anew. Exists to test that nothing is lost.
    pub fn save_rewritten(&self) -> Result<Vec<u8>> {
        self.write(true)
    }

    fn write(&self, all: bool) -> Result<Vec<u8>> {
        let mut package = self.package.clone();
        for (s, now) in self.stories.iter().zip(&self.snapshot.stories) {
            let verbatim = |b: &Block| -> Option<&str> {
                let (range, was) = s.origin.get(&b.id())?;
                (!all && was == b).then(|| &s.source[range.clone()])
            };
            let same_order = now.blocks.iter().map(Block::id).eq(s.roots.iter().copied());
            if same_order && now.blocks.iter().all(|b| verbatim(b).is_some()) {
                continue;
            }
            let mut out = s.frame.head.clone();
            now.blocks.iter().for_each(|b| store::write_block(b, &verbatim, &mut out));
            out.push_str(&s.frame.tail);
            package.set(&s.frame.part, out.into_bytes());
        }
        for (s, kind) in self.sheets.iter().zip(SHEETS) {
            let now = s.read().entries;
            if now == s.origin && !(all && s.readable) {
                continue;
            }
            if package.get(&s.frame.part).is_none() {
                let content_type = format!("application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml");
                package.add_named(&s.frame.part, &content_type, Vec::new())?;
                package.add_rel(&self.stories[0].frame.part, kind, &s.frame.part, false)?;
            }
            let body: String = now.iter().map(|(_, x)| &**x).collect();
            package.set(&s.frame.part, format!("{}{body}{}", s.frame.head, s.frame.tail).into_bytes());
        }
        package.write()
    }
}

/// A copy of `blocks` with the touched paragraphs replaced, or `None` when none is in here.
fn replace(blocks: &[Block], touched: &HashSet<NodeId>, paras: &HashMap<NodeId, Arc<Para>>) -> Option<Vec<Block>> {
    let mut out: Option<Vec<Block>> = None;
    for (i, b) in blocks.iter().enumerate() {
        let new = match b {
            Block::Para(p) if touched.contains(&p.id) => Block::Para(paras[&p.id].clone()),
            Block::Group(g) => match replace(&g.kids, touched, paras) {
                Some(kids) => Block::Group(Arc::new(Group { kids, ..(**g).clone() })),
                None => continue,
            },
            _ => continue,
        };
        out.get_or_insert_with(|| blocks.to_vec())[i] = new;
    }
    out
}

fn all_links(package: &Package, stories: &[StoryStore]) -> HashMap<String, Vec<Rel>> {
    stories.iter().map(|s| (s.frame.part.clone(), package.rels(&s.frame.part))).collect()
}

fn remember(b: &Block, origin: &mut HashMap<NodeId, (std::ops::Range<usize>, Block)>) {
    if let Some(slot) = origin.get_mut(&b.id()) {
        slot.1 = b.clone();
    }
    if let Block::Group(g) = b {
        g.kids.iter().for_each(|k| remember(k, origin));
    }
}

/// Splits a part around the inside of `holder`, turning `<w:body/>` into a pair of tags.
fn frame(part: &str, source: &str, holder: &El) -> Frame {
    let (head, tail) = if holder.inner.is_empty() && source[..holder.range.end].ends_with("/>") {
        (format!("{}>", &source[..holder.range.end - 2]), format!("</{}>{}", holder.name, &source[holder.range.end..]))
    } else {
        (source[..holder.inner.start].to_string(), source[holder.inner.end..].to_string())
    };
    Frame { part: part.into(), head, tail }
}

fn read_story(
    package: &Package,
    store: &LoroDoc,
    part: &str,
    holder: Option<&str>,
    story: usize,
    ids: &mut Ids,
) -> Result<StoryStore> {
    let parsed = parse_part(package.get(part).ok_or(Error::NotDocx)?)?;
    let content = match holder {
        Some(h) => parsed.root.get(h).ok_or(Error::NotDocx)?,
        None => &parsed.root,
    };
    let tree = store.get_tree(format!("story:{part}"));
    tree.enable_fractional_index(0);
    let mut origin = HashMap::new();
    store::import_blocks(&tree, TreeParentId::Root, content, &parsed, &mut |id, e| {
        let id = ids.name(story, id);
        origin.insert(id, (e.range.clone(), Block::Raw(Arc::new(Raw { id, xml: String::new() }))));
    })?;
    let roots = tree.children(TreeParentId::Root).unwrap_or_default().into_iter().map(|t| ids.name(story, t)).collect();
    Ok(StoryStore { frame: frame(part, &parsed.source, content), tree, source: parsed.source.clone(), origin, roots })
}

/// The key of a definition: its id where it has one, otherwise its element name.
fn entry_key(e: &El) -> String {
    let id = match e.name.as_str() {
        "w:style" => e.attr("w:styleId"),
        "w:abstractNum" => e.attr("w:abstractNumId"),
        "w:num" => e.attr("w:numId"),
        _ => None,
    };
    let kind = key_of(&e.name);
    id.map_or_else(|| kind.clone(), |id| format!("{kind}:{id}"))
}

fn read_sheet(package: &Package, store: &LoroDoc, kind: &str, part: Option<String>) -> Result<SheetStore> {
    let map = store.get_map(format!("sheet:{kind}"));
    let main = package.main_part()?;
    let folder = main.rsplit_once('/').map_or(String::new(), |(f, _)| format!("{f}/"));
    let part = part.unwrap_or_else(|| format!("{folder}{kind}.xml"));
    // Without the part, or with a damaged one, start from an empty list. Nothing is written unless
    // a definition is added.
    let found = package.get(&part).and_then(|b| parse_part(b).ok());
    let readable = found.is_some();
    let parsed = found.map_or_else(
        || {
            let ns = crate::xml::namespace("w").expect("w is one of our prefixes");
            parse_part(&part_bytes(&El::new(&format!("w:{kind}")).with("xmlns:w", ns)))
        },
        Ok,
    )?;
    let mut origin: Vec<(String, Arc<str>)> = Vec::new();
    for e in parsed.root.els() {
        let mut key = entry_key(e);
        while origin.iter().any(|(k, _)| *k == key) {
            key.push('+');
        }
        let xml = parsed.slice(&e.range);
        map.insert(&key, xml)?;
        origin.push((key, xml.into()));
    }
    Ok(SheetStore { frame: frame(&part, &parsed.source, &parsed.root), map, origin, readable })
}

impl SheetStore {
    /// Current entries: the original order first, then new ones by key. New list definitions go
    /// before the lists that use them, as the standard requires.
    fn read(&self) -> Sheet {
        let mut now: HashMap<String, Arc<str>> = HashMap::new();
        self.map.for_each(|k, v| {
            if let Ok(LoroValue::String(s)) = v.into_value() {
                now.insert(k.to_string(), s.as_str().into());
            }
        });
        let mut entries: Vec<_> = self.origin.iter().filter_map(|(k, _)| Some((k.clone(), now.remove(k)?))).collect();
        let mut new: Vec<_> = now.into_iter().collect();
        new.sort_by_key(|(k, _)| (k.len(), k.clone()));
        for (k, x) in new {
            let at = if k.starts_with("abstractNum:") {
                entries.iter().position(|(k, _)| k.starts_with("num:")).unwrap_or(entries.len())
            } else {
                entries.len()
            };
            entries.insert(at, (k, x));
        }
        Sheet { entries }
    }
}
