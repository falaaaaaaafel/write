//! An open document: reading it, keeping the model current, undo, and saving.
use crate::{
    Error, NoteKind, Result,
    home::{self, PROPERTIES, SOURCES},
    model::*,
    order,
    package::{Package, Rel, part_bytes},
    store::{self, Ids},
    template::{Paper, WITHOUT_STYLES},
    theme::Theme,
    xml::{El, Parsed, declared, parse_fragment, parse_part},
};
use loro::{
    ContainerID, ContainerTrait, Index, LoroDoc, LoroMap, LoroTree, LoroValue, Subscription, TreeExternalDiff, TreeID,
    TreeParentId, event::Diff,
};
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
    /// What programs and the user keep about the document, by name.
    pub properties: Arc<Sheet>,
    /// The sources that Write keeps with the document.
    pub sources: Arc<Sheet>,
    pub theme: Arc<Theme>,
    /// Links from the body to headers, images and web addresses.
    pub rels: Arc<HashMap<String, Vec<Rel>>>,
}

impl Snapshot {
    pub fn body(&self) -> &Arc<Story> {
        &self.stories[0]
    }
    pub(crate) fn sheets(&self) -> Sheets {
        [&self.styles, &self.numbering, &self.settings, &self.properties, &self.sources].map(Arc::clone)
    }
    /// The same document with other stories and sheets.
    pub(crate) fn with(&self, stories: Vec<Arc<Story>>, sheets: Sheets) -> Snapshot {
        let [styles, numbering, settings, properties, sources] = sheets;
        let (theme, rels) = (self.theme.clone(), self.rels.clone());
        Snapshot { stories, styles, numbering, settings, properties, sources, theme, rels }
    }
    /// Whether both say the same. Cheap, because what did not change is the same allocation.
    pub fn same(&self, other: &Snapshot) -> bool {
        self.sheets() == other.sheets() && self.stories.iter().zip(&other.stories).all(|(a, b)| a.same(b))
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
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(k, _)| k.as_str())
    }
    pub fn get(&self, key: &str) -> Option<El> {
        parse_fragment(self.xml(key)?).ok()
    }
    pub(crate) fn xml(&self, key: &str) -> Option<&str> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, x)| &**x)
    }
    /// Replaces a definition, or adds one at the end.
    pub(crate) fn set(&mut self, key: &str, xml: &str) {
        match self.entries.iter_mut().find(|(k, _)| k == key) {
            Some((_, x)) => *x = xml.into(),
            None => self.entries.push((key.to_string(), xml.into())),
        }
    }
}

/// Start and end of a part, around the content that is edited.
struct Frame {
    part: String,
    head: String,
    tail: String,
}

struct StoryStore {
    tree: LoroTree,
    file: Arc<StoryFile>,
}

/// A story as it was in the file.
struct StoryFile {
    frame: Frame,
    /// The part's text, with the place and content of every node in it.
    source: Arc<str>,
    origin: IdMap<(std::ops::Range<usize>, Block)>,
    /// The top level nodes, in order.
    roots: Vec<NodeId>,
}

struct SheetStore {
    map: LoroMap,
    file: Arc<SheetFile>,
}

struct SheetFile {
    frame: Frame,
    /// Entries in file order.
    origin: Vec<(String, Arc<str>)>,
    /// Whether the package had this part in a form we could read.
    readable: bool,
}

/// A document at one moment, ready to become a file. Another thread can do that while the
/// document itself changes further.
pub struct Draft {
    package: Package,
    snapshot: Arc<Snapshot>,
    stories: Vec<Arc<StoryFile>>,
    sheets: Vec<Arc<SheetFile>>,
}

/// What the store reported since the snapshot was made.
#[derive(Default)]
struct Changes {
    /// Nodes whose text or properties changed.
    nodes: HashSet<TreeID>,
    /// Nodes that gained, lost or moved children, and trees where that happened at the top.
    parents: HashSet<TreeID>,
    trees: HashSet<ContainerID>,
    sheets: bool,
}

pub struct Document {
    pub(crate) package: Package,
    pub(crate) store: LoroDoc,
    pub(crate) history: crate::edit::History,
    /// The document as it was when its citations were up to date last. `None` after steps were taken back or done again:
    /// then the history tells.
    pub(crate) settled: Option<Arc<Snapshot>>,
    /// The style that they were written in last.
    pub(crate) citer: Option<Arc<crate::citing::Citer>>,
    stories: Vec<StoryStore>,
    sheets: Vec<SheetStore>,
    snapshot: Arc<Snapshot>,
    rels: Arc<HashMap<String, Vec<Rel>>>,
    paras: IdMap<Arc<Para>>,
    ids: Ids,
    changes: Arc<Mutex<Changes>>,
    /// Kinds of parts that are in the file but could not be read.
    unread: Vec<&'static str>,
    _subscription: Subscription,
}

/// The parts edited as lists of definitions.
const SHEETS: [&str; 5] = ["styles", "numbering", "settings", PROPERTIES, SOURCES];

pub(crate) type Sheets = [Arc<Sheet>; SHEETS.len()];

/// The lines above notes that Word puts into every file: their kinds and numbers.
const LINES: [(&str, i64); 2] = [("separator", -1), ("continuationSeparator", 0)];

fn line_above(name: &str, of: &str, id: i64) -> String {
    format!(
        "<w:{name} w:type=\"{of}\" w:id=\"{id}\"><w:p><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" \
         w:lineRule=\"auto\"/></w:pPr><w:r><w:{of}/></w:r></w:p></w:{name}>"
    )
}

impl Document {
    pub fn open(bytes: &[u8]) -> Result<Self> {
        Self::from_package(Package::read(bytes)?)
    }

    /// The kinds of parts that are damaged, such as `header` or `styles`. The document is without them,
    /// and defining something new in one of them writes it anew.
    pub fn unread(&self) -> &[&'static str] {
        &self.unread
    }

    /// An empty document in American English.
    pub fn new(paper: Paper) -> Self {
        Self::new_in(paper, "en-US")
    }

    /// An empty document in the language of a tag such as `id-ID`.
    pub fn new_in(paper: Paper, language: &str) -> Self {
        crate::template::blank(paper, language).and_then(Self::from_package).expect("the built-in template is valid")
    }

    fn from_package(package: Package) -> Result<Self> {
        let main = package.main_part()?;
        let store = store::new_doc();
        let links = package.rels(&main);

        let mut ids = Ids::default();
        let mut stories = vec![read_story(&package, &store, &main, Some("w:body"), 0, &mut ids)?];
        let mut unread = vec![];
        for kind in ["header", "footer", "footnotes", "endnotes", "comments"] {
            for r in links.iter().filter(|r| r.kind == kind && !r.external) {
                // Two links can lead to one part, under names that differ in their case.
                let same = |s: &StoryStore| s.file.frame.part.to_lowercase() == r.target.to_lowercase();
                if stories.iter().any(same) {
                    continue;
                }
                // A damaged header must not keep the body from opening. Its part is saved unchanged.
                match read_story(&package, &store, &r.target, None, stories.len(), &mut ids) {
                    Ok(s) => stories.push(s),
                    Err(_) => unread.push(kind),
                }
            }
        }
        let mut sheets = Vec::new();
        for kind in SHEETS {
            let sheet = read_sheet(&package, &store, kind, &links)?;
            // The last two say nothing about how the document looks.
            let told = ![PROPERTIES, SOURCES].contains(&kind);
            if told && !sheet.file.readable && package.get(&sheet.file.frame.part).is_some() {
                unread.push(kind);
            }
            sheets.push(sheet);
        }
        unread.dedup();
        store.commit();

        let changes = Arc::new(Mutex::new(Changes::default()));
        let sink = changes.clone();
        let subscription = store.subscribe_root(Arc::new(move |e| {
            let mut c = sink.lock().expect("no code panics while holding this lock");
            for d in &e.events {
                let node = d.path.iter().rev().find_map(|(_, i)| match i {
                    Index::Node(at) => Some(*at),
                    _ => None,
                });
                match (&d.diff, node) {
                    (Diff::Tree(t), _) => {
                        let mut add = |parent: &TreeParentId| match parent {
                            TreeParentId::Node(at) => drop(c.parents.insert(*at)),
                            TreeParentId::Root => drop(c.trees.insert(d.target.clone())),
                            TreeParentId::Deleted | TreeParentId::Unexist => {}
                        };
                        for i in &t.diff {
                            match &i.action {
                                TreeExternalDiff::Create { parent, .. } => add(parent),
                                TreeExternalDiff::Move { parent, old_parent, .. } => {
                                    add(parent);
                                    add(old_parent);
                                }
                                TreeExternalDiff::Delete { old_parent, .. } => add(old_parent),
                            }
                        }
                    }
                    (_, Some(at)) => drop(c.nodes.insert(at)),
                    (_, None) => c.sheets = true,
                }
            }
        }));
        let empty = Arc::new(Snapshot {
            stories: vec![],
            styles: Arc::default(),
            numbering: Arc::default(),
            settings: Arc::default(),
            properties: Arc::default(),
            sources: Arc::default(),
            theme: Arc::new(Theme::read(&package, &main)),
            rels: Arc::default(),
        });
        let mut doc = Document {
            store,
            history: Default::default(),
            rels: Arc::new(all_links(&package, &stories)),
            package,
            stories,
            sheets,
            settled: None,
            citer: None,
            snapshot: empty,
            paras: IdMap::default(),
            ids,
            changes,
            unread,
            _subscription: subscription,
        };
        doc.read_all()?;
        // Remember what every node looked like, to recognise later which ones changed.
        let first = doc.snapshot.clone();
        doc.settled = Some(first.clone());
        for (s, snap) in doc.stories.iter_mut().zip(&first.stories) {
            let file = Arc::get_mut(&mut s.file).expect("nobody else has it yet");
            for b in &snap.blocks {
                remember(b, &mut file.origin);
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
        let mut touched = HashSet::new();
        let mut again = c.parents;
        for at in c.nodes {
            // Everything but a paragraph is read again together with what is in it.
            match self.ids.known(at).filter(|id| self.paras.remove(id).is_some()) {
                Some(id) => drop(touched.insert(id)),
                None => drop(again.insert(at)),
            }
        }
        let shape = !again.is_empty() || !c.trees.is_empty();
        let mut stories = self.snapshot.stories.clone();
        // The usual case while typing: put the new paragraphs in place of the old ones.
        let mut places = HashSet::new();
        for id in &touched {
            let (story, at) = self.ids.place(*id).ok_or_else(|| Error::Edit("a node is missing".into()))?;
            if shape {
                again.insert(at);
                continue;
            }
            self.paras.insert(*id, Arc::new(store::read_para(&self.stories[story].tree, at, *id)?));
            places.insert(story);
        }
        for at in places {
            if let Some(blocks) = replace(&stories[at].blocks, &touched, &self.paras) {
                stories[at] = Arc::new(Story { part: stories[at].part.clone(), blocks });
            }
        }
        if shape {
            self.read_again(&mut stories, again, &c.trees)?;
        }
        if shape || !touched.is_empty() || c.sheets {
            self.publish(stories, c.sheets);
        }
        Ok(())
    }

    /// Reads the given nodes again with everything they are in. All else is taken over.
    fn read_again(
        &mut self,
        stories: &mut [Arc<Story>],
        nodes: HashSet<TreeID>,
        trees: &HashSet<ContainerID>,
    ) -> Result<()> {
        let mut again = HashSet::new();
        let mut roots: Vec<bool> = self.stories.iter().map(|s| trees.contains(&s.tree.id())).collect();
        for mut at in nodes {
            // A node without a name is new, and the one it is in has been reported too.
            let Some((story, _)) = self.ids.known(at).and_then(|id| self.ids.place(id)) else { continue };
            while again.insert(at) {
                match self.stories[story].tree.parent(at) {
                    Some(TreeParentId::Node(parent)) => at = parent,
                    Some(TreeParentId::Root) => {
                        roots[story] = true;
                        break;
                    }
                    _ => break,
                }
            }
        }
        for (i, _) in roots.iter().enumerate().filter(|(_, r)| **r) {
            let old = stories[i].clone();
            let blocks = self.read_children(i, TreeParentId::Root, &old.blocks, &again)?;
            if blocks != old.blocks {
                stories[i] = Arc::new(Story { part: old.part.clone(), blocks });
            }
        }
        Ok(())
    }

    fn read_children(
        &mut self,
        story: usize,
        parent: TreeParentId,
        old: &[Block],
        again: &HashSet<TreeID>,
    ) -> Result<Vec<Block>> {
        let known: IdMap<&Block> = old.iter().map(|b| (b.id(), b)).collect();
        let tree = self.stories[story].tree.clone();
        let mut out = Vec::with_capacity(old.len() + 1);
        for at in tree.children(parent).unwrap_or_default() {
            let was = self.ids.known(at).and_then(|id| known.get(&id).copied());
            let b = match was {
                Some(b) if !again.contains(&at) => b.clone(),
                Some(Block::Group(g)) => {
                    let kids = self.read_children(story, TreeParentId::Node(at), &g.kids, again)?;
                    store::read_group(&tree, at, g.id, kids)?
                }
                _ => {
                    let paras = &mut self.paras;
                    store::read_block(&tree, story, at, &mut self.ids, &mut |at, id| read(paras, &tree, at, id))?
                }
            };
            // What is equal stays the same allocation, so that others can tell quickly.
            out.push(was.filter(|o| **o == b).cloned().unwrap_or(b));
        }
        Ok(out)
    }

    /// Whether the snapshot says what the store says. Only for tests: it reads everything.
    #[doc(hidden)]
    pub fn is_current(&mut self) -> bool {
        let (was, paras) = (self.snapshot.clone(), std::mem::take(&mut self.paras));
        let read = self.read_all().is_ok();
        let now = std::mem::replace(&mut self.snapshot, was);
        self.paras = paras;
        read && now.stories == self.snapshot.stories && now.sheets() == self.snapshot.sheets()
    }

    fn read_all(&mut self) -> Result<()> {
        let mut stories = Vec::new();
        for i in 0..self.stories.len() {
            let blocks = self.read_children(i, TreeParentId::Root, &[], &HashSet::new())?;
            stories.push(Arc::new(Story { part: self.stories[i].file.frame.part.clone(), blocks }));
        }
        self.publish(stories, true);
        Ok(())
    }

    fn publish(&mut self, stories: Vec<Arc<Story>>, sheets: bool) {
        let old = &self.snapshot;
        // What did not change stays the same, so that nobody has to look at it again.
        let sheet = |i: usize, old: &Arc<Sheet>| {
            let new = sheets.then(|| self.sheets[i].read()).filter(|new| *new != **old);
            new.map_or_else(|| old.clone(), Arc::new)
        };
        self.snapshot = Arc::new(Snapshot {
            stories,
            styles: sheet(0, &old.styles),
            numbering: sheet(1, &old.numbering),
            settings: sheet(2, &old.settings),
            properties: sheet(3, &old.properties),
            sources: sheet(4, &old.sources),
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

    /// Adds a header, a footer or another part with text of its own. Returns the link to it from the
    /// body and its first block. Like a picture, it stays when its use is undone.
    pub(crate) fn add_story(&mut self, kind: &str, root: &str, body: &str) -> Result<(String, NodeId)> {
        let head = crate::xml::root_like(root, &self.stories[0].file.frame.head);
        let xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n{head}{body}</{root}>");
        self.add_part_of_text(kind, xml, None)
    }

    /// The story that holds the notes of a kind, which is made if there is none.
    fn notes_of(&mut self, kind: NoteKind) -> Result<usize> {
        let name = kind.name();
        let main = self.stories[0].file.frame.part.clone();
        let part = self.package.rels(&main).into_iter().find(|r| r.kind == format!("{name}s") && !r.external);
        if let Some(r) = part {
            let same = |s: &StoryStore| s.file.frame.part.to_lowercase() == r.target.to_lowercase();
            return self.stories.iter().position(same).ok_or_else(|| {
                Error::Edit("the notes of this document are damaged, so it can have no new ones".into())
            });
        }
        let lines = LINES.map(|(of, id)| line_above(name, of, id)).concat();
        self.add_story(&format!("{name}s"), &format!("w:{name}s"), &lines)?;
        Ok(self.stories.len() - 1)
    }

    /// The notes of a story, with their numbers and their kinds. The lines above notes and the like have a kind, and
    /// the notes of the text have none.
    fn notes_in(&self, story: usize) -> Vec<(TreeID, Option<i64>, Option<String>)> {
        let tree = &self.stories[story].tree;
        let read = |at: TreeID| {
            let text = tree.get_meta(at).ok()?.get("a")?.into_value().ok()?.into_string().ok()?;
            let e = parse_fragment(&format!("<x{}/>", *text)).ok()?;
            Some((
                at,
                e.attr("w:id").and_then(|i| i.parse().ok()),
                e.attr("w:type").filter(|t| *t != "normal").map(str::to_string),
            ))
        };
        tree.children(TreeParentId::Root).unwrap_or_default().into_iter().filter_map(read).collect()
    }

    /// FN-04: Word uses the lines above notes only when the settings tell of them, and has lines of its own otherwise.
    fn tell_lines(&mut self, kind: NoteKind, story: usize) -> Result<()> {
        let (name, key) = (kind.name(), format!("{}Pr", kind.name()));
        let own = self.entry("settings", &key).map(|xml| parse_fragment(&xml)).transpose()?;
        let mut told = own.unwrap_or_else(|| El::new(&format!("w:{key}")));
        if told.get(&format!("w:{name}")).is_some() {
            return Ok(());
        }
        for (_, id, of) in self.notes_in(story) {
            if let (Some(id), Some(_)) = (id, of) {
                told = told.child(El::new(&format!("w:{name}")).with("w:id", id));
            }
        }
        self.set_entry("settings", &key, Some(&told.to_string()))
    }

    fn put_note(&mut self, story: usize, note: String) -> Result<NodeId> {
        let source: Arc<str> = format!("<x>{note}</x>").into();
        let parsed = Parsed { root: parse_fragment(&source)?, source };
        let tree = self.stories[story].tree.clone();
        store::import_blocks(&tree, TreeParentId::Root, &parsed.root, &parsed, &mut |_, _| {})?;
        let last = tree.children(TreeParentId::Root).and_then(|all| all.last().copied());
        Ok(self.ids.name(story, last.expect("it was put there just now")))
    }

    /// Adds a note with this content, which the text knows by a number that is still free.
    pub(crate) fn add_note(&mut self, kind: NoteKind, id: i64, content: &str) -> Result<NodeId> {
        let (story, name) = (self.notes_of(kind)?, kind.name());
        self.put_note(story, format!("<w:{name} w:id=\"{id}\">{content}</w:{name}>"))
    }

    /// The number of the next note of a kind. All those after it are free too.
    pub(crate) fn free_note(&mut self, kind: NoteKind) -> Result<i64> {
        let story = self.notes_of(kind)?;
        let all = self.notes_in(story);
        if all.iter().all(|n| n.2.is_some()) {
            self.tell_lines(kind, story)?;
        }
        Ok(all.iter().filter_map(|n| n.1).max().unwrap_or(0).max(0).saturating_add(1))
    }

    /// The places of the line above notes, and of the one above notes that go on. They are made if there are none.
    pub(crate) fn lines_above(&mut self, kind: NoteKind) -> Result<[NodeId; 2]> {
        let story = self.notes_of(kind)?;
        let mut out = [NodeId::NONE; 2];
        for (out, (of, id)) in out.iter_mut().zip(LINES) {
            let all = self.notes_in(story);
            *out = match all.iter().find(|n| n.2.as_deref() == Some(of)) {
                Some(n) => self.ids.name(story, n.0),
                None => {
                    let least = all.iter().filter_map(|n| n.1).min().map_or(id, |n| id.min(n - 1));
                    self.put_note(story, line_above(kind.name(), of, least))?
                }
            };
        }
        self.tell_lines(kind, story)?;
        Ok(out)
    }

    /// Adds a copy of a header or footer as it is now, with all that it links to. Of the marks that a
    /// document has only once, such as the names of paragraphs, it has none.
    pub(crate) fn copy_story(&mut self, part: &str, kind: &str) -> Result<(String, NodeId)> {
        let gone = || Error::Edit("that header or footer no longer exists".into());
        let file = self.stories.iter().find(|s| s.file.frame.part == part).ok_or_else(gone)?.file.clone();
        let story = self.snapshot.story(part).ok_or_else(gone)?;
        let mut xml = file.frame.head.clone();
        crate::clip::copies(&story.blocks).iter().for_each(|b| store::write_block(b, &|_| None, &mut xml));
        xml.push_str(&file.frame.tail);
        self.add_part_of_text(kind, xml, Some(part))
    }

    /// Adds a part and reads it. It links to the same things as the part `like`.
    fn add_part_of_text(&mut self, kind: &str, xml: String, like: Option<&str>) -> Result<(String, NodeId)> {
        let main = self.stories[0].file.frame.part.clone();
        let folder = main.rsplit_once('/').map_or(String::new(), |(f, _)| format!("{f}/"));
        let kind_of = format!("application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml");
        // There is only one with notes of a kind, which needs no number.
        let only = format!("{folder}{kind}.xml");
        let part = if kind.ends_with("notes") && self.package.get(&only).is_none() {
            self.package.add_named(&only, &kind_of, xml.into_bytes())?;
            only
        } else {
            self.package.add_part(&format!("{folder}{kind}"), "xml", &kind_of, xml.into_bytes())?
        };
        if let Some(like) = like {
            self.package.copy_rels(like, &part);
        }
        let rel = self.package.add_rel(&main, kind, &part, false)?;
        let new = read_story(&self.package, &self.store, &part, None, self.stories.len(), &mut self.ids)?;
        let first = *new.file.roots.first().ok_or_else(|| Error::Edit("this part would be empty".into()))?;
        self.stories.push(new);
        self.rels = Arc::new(all_links(&self.package, &self.stories));
        // The store tells what is in it when this step ends.
        let mut now = (*self.snapshot).clone();
        now.stories.push(Arc::new(Story { part, blocks: vec![] }));
        now.rels = self.rels.clone();
        self.snapshot = Arc::new(now);
        Ok((rel, first))
    }

    /// The last block of the story that this node is in.
    pub(crate) fn last_block(&mut self, near: NodeId) -> Result<NodeId> {
        let (tree, _) = self.node(near)?;
        let last = tree.children(TreeParentId::Root).and_then(|all| all.last().copied());
        let last = last.ok_or_else(|| Error::Edit("the document is empty".into()))?;
        Ok(self.name_beside(near, last))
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
    /// The start of the part that holds this node, where its names are declared.
    pub(crate) fn head_of(&self, id: NodeId) -> Option<&str> {
        self.ids.place(id).map(|(story, _)| self.stories[story].file.frame.head.as_str())
    }
    /// The names that the parts of the document declare, those of the part with this node first.
    pub(crate) fn names_near(&self, near: NodeId) -> Vec<(String, String)> {
        let mut out = self.head_of(near).map(declared).unwrap_or_default();
        for (name, uri) in self.stories.iter().flat_map(|s| declared(&s.file.frame.head)) {
            if !out.iter().any(|(n, _)| *n == name) {
                out.push((name, uri));
            }
        }
        out
    }
    pub(crate) fn part_of(&self, id: NodeId) -> Option<String> {
        self.ids.place(id).map(|(story, _)| self.stories[story].file.frame.part.clone())
    }

    /// Changes the document until it reads as `want`.
    pub(crate) fn restore(&mut self, want: &[Arc<Story>], sheets: &Sheets) -> Result<()> {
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

    /// One definition as it is right now.
    pub(crate) fn entry(&self, sheet: &str, key: &str) -> Option<String> {
        let map = &self.sheets[SHEETS.iter().position(|s| *s == sheet).expect("sheet names are fixed")].map;
        Some(map.get(key)?.into_value().ok()?.into_string().ok()?.to_string())
    }

    /// All definitions of a sheet as they are right now, in no order.
    pub(crate) fn entries(&self, sheet: &str) -> Vec<String> {
        let map = &self.sheets[SHEETS.iter().position(|s| *s == sheet).expect("sheet names are fixed")].map;
        let mut out = Vec::new();
        map.for_each(|_, v| out.extend(v.into_value().ok().and_then(|v| v.into_string().ok()).map(|s| s.to_string())));
        out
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
        self.draft().write(false)
    }

    /// Like [`Self::save`], but writes every paragraph anew. Exists to test that nothing is lost.
    pub fn save_rewritten(&self) -> Result<Vec<u8>> {
        self.draft().write(true)
    }

    /// The document as it is now, to be saved elsewhere.
    pub fn draft(&self) -> Draft {
        Draft {
            package: self.package.clone(),
            snapshot: self.snapshot.clone(),
            stories: self.stories.iter().map(|s| s.file.clone()).collect(),
            sheets: self.sheets.iter().map(|s| s.file.clone()).collect(),
        }
    }
}

impl Draft {
    /// What will be in the file.
    pub fn snapshot(&self) -> &Arc<Snapshot> {
        &self.snapshot
    }

    pub fn save(self) -> Result<Vec<u8>> {
        self.write(false)
    }

    /// Writes the kind of file that goes with this extension: `docx`, `docm`, `dotx` or `dotm`.
    pub fn save_as(mut self, extension: &str) -> Result<Vec<u8>> {
        self.package.become_kind(extension)?;
        self.write(false)
    }

    fn write(self, all: bool) -> Result<Vec<u8>> {
        let mut package = self.package;
        let mut changed = false;
        for (s, now) in self.stories.iter().zip(&self.snapshot.stories) {
            let verbatim = |b: &Block| -> Option<&str> {
                let (range, was) = s.origin.get(&b.id())?;
                (!all && was == b).then(|| &s.source[range.clone()])
            };
            let same_order = now.blocks.iter().map(Block::id).eq(s.roots.iter().copied());
            if same_order && now.blocks.iter().all(|b| verbatim(b).is_some()) {
                continue;
            }
            changed = true;
            let mut body = String::with_capacity(s.source.len());
            now.blocks.iter().for_each(|b| store::write_block(b, &verbatim, &mut body));
            package.set(&s.frame.part, s.frame.around(&body));
        }
        for ((s, now), kind) in self.sheets.iter().zip(self.snapshot.sheets()).zip(SHEETS) {
            // Word reads a text again only when it does not say here that this was done.
            let stale = |name: &str| changed && kind == "settings" && name == "proofState";
            let told = now.entries.iter().any(|(name, _)| stale(name));
            if now.entries == s.origin && !told && !(all && s.readable) {
                continue;
            }
            if package.get(&s.frame.part).is_none() {
                home::add(&mut package, kind, &self.snapshot.stories[0].part, &s.frame.part)?;
            }
            let body: String = now.entries.iter().filter(|(name, _)| !stale(name)).map(|(_, x)| &**x).collect();
            package.set(&s.frame.part, s.frame.around(&body));
        }
        package.tidy()?;
        package.write()
    }
}

impl Frame {
    /// The whole part with this between its tags.
    fn around(&self, body: &str) -> Vec<u8> {
        let mut out = crate::xml::declare(&self.head, body);
        out.reserve(body.len() + self.tail.len());
        out.push_str(body);
        out.push_str(&self.tail);
        out.into_bytes()
    }
}

/// A paragraph, from memory if it was read before.
fn read(paras: &mut IdMap<Arc<Para>>, tree: &LoroTree, at: TreeID, id: NodeId) -> Result<Arc<Para>> {
    if let Some(p) = paras.get(&id) {
        return Ok(p.clone());
    }
    let p = Arc::new(store::read_para(tree, at, id)?);
    paras.insert(id, p.clone());
    Ok(p)
}

/// A copy of `blocks` with the touched paragraphs replaced, or `None` when none is in here.
fn replace(blocks: &[Block], touched: &HashSet<NodeId>, paras: &IdMap<Arc<Para>>) -> Option<Vec<Block>> {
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
    stories.iter().map(|s| &s.file.frame.part).map(|p| (p.clone(), package.rels(p))).collect()
}

fn remember(b: &Block, origin: &mut IdMap<(std::ops::Range<usize>, Block)>) {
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
    let mut origin = IdMap::default();
    store::import_blocks(&tree, TreeParentId::Root, content, &parsed, &mut |id, e| {
        let id = ids.name(story, id);
        origin.insert(id, (e.range.clone(), Block::Raw(Arc::new(Raw { id, xml: String::new() }))));
    })?;
    let roots = tree.children(TreeParentId::Root).unwrap_or_default().into_iter().map(|t| ids.name(story, t)).collect();
    let file = StoryFile { frame: frame(part, &parsed.source, content), source: parsed.source.clone(), origin, roots };
    Ok(StoryStore { tree, file: Arc::new(file) })
}

/// The key of a definition: its id where it has one, otherwise its element name.
fn entry_key(e: &El) -> String {
    let id = match e.name.as_str() {
        "w:style" => e.attr("w:styleId"),
        "w:abstractNum" => e.attr("w:abstractNumId"),
        "w:num" => e.attr("w:numId"),
        _ if e.local() == "property" => e.attr("name"),
        "source" | "style" => e.attr("key"),
        _ => None,
    };
    let kind = if e.local() == "property" { "property".into() } else { key_of(&e.name) };
    id.map_or_else(|| kind.clone(), |id| format!("{kind}:{id}"))
}

fn read_sheet(package: &Package, store: &LoroDoc, kind: &str, links: &[Rel]) -> Result<SheetStore> {
    let map = store.get_map(format!("sheet:{kind}"));
    let part = home::part(package, kind, links)?;
    // Without the part, or with a damaged one, start from an empty list. Nothing is written unless
    // a definition is added.
    let found = package.get(&part).and_then(|b| parse_part(b).ok());
    let readable = found.is_some();
    let parsed = found.map_or_else(|| parse_part(&part_bytes(&home::root(kind, package.is_strict()))), Ok)?;
    let mut origin: Vec<(String, Arc<str>)> = Vec::new();
    // Definitions that have the same key get others with a plus at the end.
    let (mut taken, mut doubles) = (HashSet::new(), HashMap::<String, usize>::new());
    for e in parsed.root.els() {
        let base = entry_key(e);
        let mut key = base.clone();
        while !taken.insert(key.clone()) {
            let n = doubles.entry(base.clone()).or_default();
            *n += 1;
            key = if *n == 1 { format!("{base}+") } else { format!("{base}+{n}+") };
        }
        let xml = parsed.slice(&e.range);
        map.insert(&key, xml)?;
        origin.push((key, xml.into()));
    }
    if kind == "styles" && !readable {
        // It is written only with the first style that is added, and then the rest of the text keeps its look.
        map.insert("docDefaults", WITHOUT_STYLES)?;
        origin.push(("docDefaults".into(), WITHOUT_STYLES.into()));
    }
    let file = SheetFile { frame: frame(&part, &parsed.source, &parsed.root), origin, readable };
    Ok(SheetStore { map, file: Arc::new(file) })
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
        let mut entries: Vec<_> =
            self.file.origin.iter().filter_map(|(k, _)| Some((k.clone(), now.remove(k)?))).collect();
        let mut new: Vec<_> = now.into_iter().collect();
        new.sort_by_key(|(k, _)| (k.len(), k.clone()));
        let settings = self.file.frame.part.ends_with("settings.xml");
        for (k, x) in new {
            let rank = |k: &str| order::rank(order::SETTINGS, k);
            let at = if k.starts_with("abstractNum:") {
                entries.iter().position(|(k, _)| k.starts_with("num:"))
            } else if settings {
                entries.iter().position(|(o, _)| rank(o) > rank(&k))
            } else {
                None
            };
            entries.insert(at.unwrap_or(entries.len()), (k, x));
        }
        Sheet { entries }
    }
}
