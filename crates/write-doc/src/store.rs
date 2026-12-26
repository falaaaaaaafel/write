//! Moves document content between XML and the mergeable store (Loro), in both directions.
//!
//! Every paragraph is one tree node with one text. Formatting becomes text marks named after the
//! property elements, and anything that is not text becomes an [`OBJECT`] character that carries
//! its original XML. The store is the only truth; the model is always read back from it.
use crate::{
    Error, Result,
    model::*,
    order,
    xml::{El, Node, Parsed, escape_text},
};
use loro::{ExpandType, LoroDoc, LoroMap, LoroText, LoroTree, LoroValue, StyleConfig, TextDelta, TreeID, TreeParentId};
use std::{
    collections::{BTreeMap, HashMap},
    fmt::Write,
    sync::Arc,
};

impl From<loro::LoroError> for Error {
    fn from(e: loro::LoroError) -> Self {
        Error::Edit(e.to_string())
    }
}

/// Marks that turn an [`OBJECT`] character into something.
const OBJ_MARKS: [(&str, ObjKind); 4] =
    [("#r", ObjKind::InRun), ("#x", ObjKind::Beside), ("#o", ObjKind::Open), ("#c", ObjKind::Close)];

/// Wrappers around runs whose content stays editable.
const WRAPPERS: &[&str] = &[
    "w:hyperlink",
    "w:ins",
    "w:del",
    "w:moveFrom",
    "w:moveTo",
    "w:smartTag",
    "w:customXml",
    "w:fldSimple",
    "w:dir",
    "w:bdo",
    "w:sdt",
];

/// Children that describe their parent. They are read with it and are not content.
const HEADS: &[&str] =
    &["w:pPr", "w:tblPr", "w:tblGrid", "w:trPr", "w:tblPrEx", "w:tcPr", "w:smartTagPr", "w:customXmlPr", "w:fldData"];

/// Leftovers of Word's own layout and proofing. They describe the old text, so they are dropped
/// from paragraphs that change.
const STALE: [&str; 2] = ["w:proofErr", "w:lastRenderedPageBreak"];

pub fn new_doc() -> LoroDoc {
    let doc = LoroDoc::new();
    // Marks never spread to text typed at their edge: every insertion states its own formatting.
    // Spreading would also break undo, since text it brings back would lean on a neighbour's mark
    // and lose its formatting when that neighbour is undone.
    doc.config_default_text_style(Some(StyleConfig { expand: ExpandType::None }));
    doc
}

/// One character of paragraph content on its way in or out.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub ch: char,
    pub props: Props,
    pub obj: Option<Obj>,
}

impl Item {
    pub fn letter(ch: char, props: &Props) -> Item {
        Item { ch, props: props.clone(), obj: None }
    }

    pub fn object(kind: ObjKind, xml: &str, props: &Props) -> Item {
        Item { ch: OBJECT, props: props.clone(), obj: Some(Obj { kind, xml: xml.into() }) }
    }

    /// Whether it is a part of a field that is not its text.
    pub(crate) fn of_field(&self) -> bool {
        self.obj.as_ref().is_some_and(|o| matches!(o.name(), "w:fldChar" | "w:instrText"))
    }
}

/// Text of an element: Word ignores space at the ends unless told to keep it, there or for the whole part.
fn run_text(t: &El, part: &El) -> String {
    let s = t.text();
    if t.attr("xml:space").or(part.attr("xml:space")) == Some("preserve") {
        s
    } else {
        s.trim_matches([' ', '\t', '\n', '\r']).to_string()
    }
}

/// Flattens paragraph content into items. The result says everything [`write_items`] needs.
pub fn read_items(p: &El, src: &Parsed) -> Vec<Item> {
    let mut out = Vec::new();
    read_inline(p, src, false, &mut out);
    out
}

fn read_inline(parent: &El, src: &Parsed, deleted: bool, out: &mut Vec<Item>) {
    let all_space = src.root.attr("xml:space") == Some("preserve");
    let obj = |kind, xml: &str, props: &Props| {
        // Text in a box is read without the part around it, so it says there itself that its space counts.
        let xml = if all_space && xml.contains("<w:txbxContent") {
            xml.replace("<w:t>", "<w:t xml:space=\"preserve\">").into()
        } else {
            xml.into()
        };
        Item { ch: OBJECT, props: props.clone(), obj: Some(Obj { kind, xml }) }
    };
    let none = Props::default();
    for e in parent.els() {
        match e.name.as_str() {
            n if HEADS.contains(&n) || STALE.contains(&n) => {}
            "w:r" => {
                let props = e.get("w:rPr").map_or_else(Props::default, |r| read_props(r, src));
                for k in e.els() {
                    match k.name.as_str() {
                        "w:rPr" => {}
                        n if STALE.contains(&n) => {}
                        // The wrong one of the two is kept as it stands, like any other oddity.
                        "w:t" | "w:delText" if (k.name == "w:delText") == deleted => {
                            out.extend(
                                run_text(k, &src.root)
                                    .chars()
                                    .map(|ch| match ch {
                                        // In the file these are plain spaces; the characters mean tab and break here.
                                        '\t' | '\n' | '\r' => ' ',
                                        c => c,
                                    })
                                    .map(|ch| Item { ch, props: props.clone(), obj: None }),
                            );
                        }
                        "w:tab" if k.attrs.is_empty() => out.push(Item { ch: '\t', props: props.clone(), obj: None }),
                        "w:br" if k.attrs.is_empty() => out.push(Item { ch: '\n', props: props.clone(), obj: None }),
                        _ => out.push(obj(ObjKind::InRun, src.slice(&k.range), &props)),
                    }
                }
            }
            n if WRAPPERS.contains(&n) => {
                // The part that holds the runs is the element itself, except for content controls.
                let inner = if n == "w:sdt" { e.get("w:sdtContent") } else { Some(e) };
                let Some(inner) = inner.filter(|i| !i.kids.is_empty()) else {
                    out.push(obj(ObjKind::Beside, src.slice(&e.range), &none));
                    continue;
                };
                out.push(obj(ObjKind::Open, &src.source[e.range.start..body_start(inner)], &none));
                read_inline(inner, src, deleted || n == "w:del", out);
                out.push(obj(ObjKind::Close, &src.source[inner.inner.end..e.range.end], &none));
            }
            _ => out.push(obj(ObjKind::Beside, src.slice(&e.range), &none)),
        }
    }
}

/// Where the content of a wrapper starts, after its own properties.
fn body_start(e: &El) -> usize {
    e.els().take_while(|k| HEADS.contains(&k.name.as_str())).last().map_or(e.inner.start, |h| h.range.end)
}

/// Reads the children of a property element such as `w:rPr`.
pub fn read_props(e: &El, src: &Parsed) -> Props {
    e.els().map(|k| (key_of(&k.name), src.slice(&k.range).to_string())).collect()
}

/// Writes paragraph content. Neighbouring characters with equal formatting share a run.
pub fn write_items<'a>(runs: impl Iterator<Item = (&'a Run, &'a str)>, out: &mut String) {
    let mut open_run: Option<Props> = None;
    // Wrappers currently open, to know whether text counts as deleted and to repair lost halves.
    let mut wraps: Vec<Obj> = Vec::new();
    let close_run = |open: &mut Option<Props>, out: &mut String| {
        if open.take().is_some() {
            out.push_str("</w:r>");
        }
    };
    for (run, text) in runs {
        let in_run = run.obj.as_ref().is_none_or(|o| o.kind == ObjKind::InRun);
        if !in_run || open_run.as_ref() != Some(&run.props) {
            close_run(&mut open_run, out);
        }
        if in_run && open_run.is_none() {
            out.push_str("<w:r>");
            if !run.props.is_empty() {
                let _ = write!(out, "<w:rPr>{}</w:rPr>", order::join(&run.props, order::RPR));
            }
            open_run = Some(run.props.clone());
        }
        match &run.obj {
            None => write_text(text, wraps.iter().any(|w| w.name() == "w:del"), out),
            Some(o) => match o.kind {
                ObjKind::InRun | ObjKind::Beside => out.push_str(&o.xml),
                ObjKind::Open => {
                    out.push_str(&o.xml);
                    wraps.push(o.clone());
                }
                // A closing half without its opening half would break the file.
                ObjKind::Close if wraps.pop().is_some() => out.push_str(&o.xml),
                ObjKind::Close => {}
            },
        }
    }
    close_run(&mut open_run, out);
    while let Some(w) = wraps.pop() {
        out.push_str(&closing_of(&w));
    }
}

fn closing_of(open: &Obj) -> String {
    if open.name() == "w:sdt" { "</w:sdtContent></w:sdt>".into() } else { format!("</{}>", open.name()) }
}

fn write_text(text: &str, deleted: bool, out: &mut String) {
    let tag = if deleted { "w:delText" } else { "w:t" };
    for piece in text.split_inclusive(['\t', '\n']) {
        let (body, end) = match piece.chars().last() {
            Some('\t') => (&piece[..piece.len() - 1], "<w:tab/>"),
            Some('\n') => (&piece[..piece.len() - 1], "<w:br/>"),
            _ => (piece, ""),
        };
        if !body.is_empty() {
            let spaced = body.starts_with(char::is_whitespace) || body.ends_with(char::is_whitespace);
            let _ = write!(out, "<{tag}{}>", if spaced { " xml:space=\"preserve\"" } else { "" });
            escape_text(body, out);
            let _ = write!(out, "</{tag}>");
        }
        out.push_str(end);
    }
}

// --- XML into the store ---------------------------------------------------------------------

/// Adds the content of `parent` below `at`. `seen` is told where each new node came from.
pub fn import_blocks(
    tree: &LoroTree,
    at: TreeParentId,
    parent: &El,
    src: &Parsed,
    seen: &mut impl FnMut(TreeID, &El),
) -> Result<()> {
    let heads = |n: usize| parent.kids[..n].iter().filter_map(|k| if let Node::El(e) = k { Some(e) } else { None });
    for (n, kid) in parent.kids.iter().enumerate() {
        let e = match kid {
            Node::El(e) => e,
            Node::Text(t) if t.trim().is_empty() => continue,
            // No text belongs here and Word does not show it, but it was in the file.
            Node::Text(t) => {
                let mut xml = String::new();
                escape_text(t, &mut xml);
                raw(&tree.get_meta(tree.create(at)?)?, "raw", &xml)?;
                continue;
            }
        };
        // Only the first of its kind describes the parent. A stray second one is kept as it is.
        if HEADS.contains(&e.name.as_str()) && !heads(n).any(|k| k.name == e.name) {
            continue;
        }
        let id = tree.create(at)?;
        let meta = tree.get_meta(id)?;
        seen(id, e);
        let attrs = |m: &LoroMap| -> Result<()> {
            if !e.attrs.is_empty() {
                let mut open = String::new();
                e.write_open(&mut open);
                m.insert("a", &open[e.name.len() + 1..open.len() - 1])?;
            }
            Ok(())
        };
        let props = |m: &LoroMap, name: &str| -> Result<()> {
            if let Some(p) = e.get(name) {
                for (k, v) in read_props(p, src).iter() {
                    m.insert(&format!("p.{k}"), v)?;
                }
            }
            Ok(())
        };
        match e.name.as_str() {
            "w:p" => {
                meta.insert("k", "p")?;
                attrs(&meta)?;
                props(&meta, "w:pPr")?;
                let text = meta.insert_container("t", LoroText::new())?;
                put_items(&text, 0, &read_items(e, src))?;
            }
            "w:tbl" => {
                meta.insert("k", "tbl")?;
                attrs(&meta)?;
                props(&meta, "w:tblPr")?;
                if let Some(g) = e.get("w:tblGrid") {
                    meta.insert("s", src.slice(&g.range))?;
                }
                import_blocks(tree, id.into(), e, src, seen)?;
            }
            "w:tr" => {
                meta.insert("k", "tr")?;
                attrs(&meta)?;
                props(&meta, "w:trPr")?;
                if let Some(x) = e.get("w:tblPrEx") {
                    meta.insert("s", src.slice(&x.range))?;
                }
                import_blocks(tree, id.into(), e, src, seen)?;
            }
            "w:tc" => {
                meta.insert("k", "tc")?;
                attrs(&meta)?;
                props(&meta, "w:tcPr")?;
                import_blocks(tree, id.into(), e, src, seen)?;
            }
            "w:footnote" | "w:endnote" | "w:comment" => {
                meta.insert("k", "note")?;
                meta.insert("s", e.name.as_str())?;
                attrs(&meta)?;
                import_blocks(tree, id.into(), e, src, seen)?;
            }
            "w:sdt" | "w:customXml" => {
                let inner = if e.name == "w:sdt" { e.get("w:sdtContent") } else { Some(e) };
                match inner.filter(|i| !i.kids.is_empty()) {
                    Some(inner) => {
                        meta.insert("k", "wrap")?;
                        meta.insert("s", &src.source[e.range.start..body_start(inner)])?;
                        meta.insert("e", &src.source[inner.inner.end..e.range.end])?;
                        import_blocks(tree, id.into(), inner, src, seen)?;
                    }
                    None => raw(&meta, "raw", src.slice(&e.range))?,
                }
            }
            "w:sectPr" => raw(&meta, "sect", src.slice(&e.range))?,
            _ => raw(&meta, "raw", src.slice(&e.range))?,
        }
    }
    Ok(())
}

fn raw(meta: &LoroMap, kind: &str, xml: &str) -> Result<()> {
    meta.insert("k", kind)?;
    meta.insert("s", xml)?;
    Ok(())
}

/// Inserts items at a character position and gives them exactly the formatting they carry.
pub fn put_items(text: &LoroText, at: usize, items: &[Item]) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    text.insert(at, &items.iter().map(|i| i.ch).collect::<String>())?;
    // Text inserted inside formatted text takes its marks; clear what the items do not have.
    let mut inherited: BTreeMap<String, String> = BTreeMap::new();
    if at > 0 {
        for d in text.slice_delta(at, at + 1, loro::cursor::PosType::Unicode)? {
            if let TextDelta::Insert { attributes: Some(a), .. } = d {
                inherited.extend(a.iter().filter_map(|(k, v)| Some((k.clone(), v.as_string()?.to_string()))));
            }
        }
    }
    let mut keys: Vec<&str> = inherited.keys().map(String::as_str).collect();
    let mut prev: Option<&Props> = None;
    for i in items {
        if prev != Some(&i.props) {
            keys.extend(i.props.iter().map(|(k, _)| k));
            prev = Some(&i.props);
        }
    }
    keys.sort_unstable();
    keys.dedup();
    for key in keys {
        let old = inherited.get(key).map(String::as_str);
        let mut start = at;
        for (new, n) in lengths(items.iter().map(|i| i.props.get(key))) {
            match new {
                Some(v) if new != old => text.mark(start..start + n, key, v)?,
                None if old.is_some() => text.unmark(start..start + n, key)?,
                _ => {}
            }
            start += n;
        }
    }
    for (n, i) in items.iter().enumerate() {
        if let Some(o) = &i.obj {
            let key = OBJ_MARKS.iter().find(|(_, k)| *k == o.kind).expect("every kind has a mark").0;
            text.mark(at + n..at + n + 1, key, &*o.xml)?;
        }
    }
    Ok(())
}

// --- The store into the model ---------------------------------------------------------------

fn string(m: &LoroMap, key: &str) -> String {
    m.get(key)
        .and_then(|v| v.into_value().ok())
        .and_then(|v| v.into_string().ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

/// The text container of a paragraph. Looked up each time, since undo can replace it.
pub fn text_of(tree: &LoroTree, id: TreeID) -> Result<LoroText> {
    let text = tree.get_meta(id)?.get("t").and_then(|v| v.into_container().ok()).and_then(|c| c.into_text().ok());
    text.ok_or_else(|| Error::Edit("this place holds no text".into()))
}

pub fn meta_props(meta: &LoroMap) -> Props {
    let mut v = Vec::new();
    meta.for_each(|k, value| {
        if let (Some(k), Ok(LoroValue::String(s))) = (k.strip_prefix("p."), value.into_value()) {
            v.push((k.to_string(), s.to_string()));
        }
    });
    v.into_iter().collect()
}

pub fn read_para(tree: &LoroTree, at: TreeID, id: NodeId) -> Result<Para> {
    let meta = tree.get_meta(at)?;
    let mut p = Para { id, attrs: string(&meta, "a"), props: meta_props(&meta), text: String::new(), runs: Vec::new() };
    for d in text_of(tree, at)?.to_delta() {
        let TextDelta::Insert { insert, attributes } = d else { continue };
        let (mut obj, mut props) = (None, Vec::new());
        for (k, v) in attributes.into_iter().flatten() {
            // Removed marks stay behind as null.
            let LoroValue::String(v) = v else { continue };
            match OBJ_MARKS.iter().find(|(m, _)| *m == k) {
                Some((_, kind)) => obj = Some(Obj { kind: *kind, xml: v.as_str().into() }),
                None => props.push((k, v.to_string())),
            }
        }
        // Only what goes inside a run can be formatted, so formatting on the rest means nothing.
        let plain = obj.as_ref().is_some_and(|o| o.kind != ObjKind::InRun);
        let props: Props = if plain { Props::default() } else { props.into_iter().collect() };
        for (is_obj, piece) in split_objects(&insert, obj.is_some()) {
            let obj = if is_obj { obj.clone() } else { None };
            let len = piece.chars().count();
            match p.runs.last_mut() {
                Some(r) if obj.is_none() && r.obj.is_none() && r.props == props => r.len += len,
                _ => p.runs.push(Run { len, props: props.clone(), obj }),
            }
        }
        p.text.push_str(&insert);
    }
    Ok(p)
}

/// Equal neighbours arrive as one string, but every object is a run of its own.
fn split_objects(s: &str, marked: bool) -> Vec<(bool, &str)> {
    if !marked {
        return vec![(false, s)];
    }
    s.char_indices().map(|(i, c)| (c == OBJECT, &s[i..i + c.len_utf8()])).collect()
}

/// Links the ids used in the model to nodes in the store. The model's ids outlive the nodes, so a
/// paragraph that is deleted and brought back is still the same paragraph to everyone else.
#[derive(Default)]
pub struct Ids {
    places: IdMap<(usize, TreeID)>,
    names: HashMap<TreeID, NodeId>,
    next: u64,
}

impl Ids {
    /// The id of a node, made up when it is new.
    pub fn name(&mut self, story: usize, at: TreeID) -> NodeId {
        if let Some(id) = self.names.get(&at) {
            return *id;
        }
        self.next += 1;
        self.bind(NodeId(self.next), story, at);
        NodeId(self.next)
    }
    pub fn bind(&mut self, id: NodeId, story: usize, at: TreeID) {
        self.places.insert(id, (story, at));
        self.names.insert(at, id);
    }
    /// The id of a node that has one.
    pub fn known(&self, at: TreeID) -> Option<NodeId> {
        self.names.get(&at).copied()
    }
    /// The story and node behind an id.
    pub fn place(&self, id: NodeId) -> Option<(usize, TreeID)> {
        self.places.get(&id).copied()
    }
}

/// Reads one node. `para` supplies paragraphs, so unchanged ones can come from a cache.
pub fn read_block(
    tree: &LoroTree,
    story: usize,
    at: TreeID,
    ids: &mut Ids,
    para: &mut impl FnMut(TreeID, NodeId) -> Result<Arc<Para>>,
) -> Result<Block> {
    let meta = tree.get_meta(at)?;
    let id = ids.name(story, at);
    let kind = string(&meta, "k");
    if kind == "p" {
        return Ok(Block::Para(para(at, id)?));
    }
    if group_kind(&kind).is_none() {
        let raw = Arc::new(Raw { id, xml: string(&meta, "s") });
        return Ok(if kind == "sect" { Block::Section(raw) } else { Block::Raw(raw) });
    }
    let mut kids = Vec::new();
    for k in tree.children(at).unwrap_or_default() {
        kids.push(read_block(tree, story, k, ids, para)?);
    }
    read_group(tree, at, id, kids)
}

/// Whether a node is neither a paragraph nor holds any, such as the start of a bookmark.
pub fn is_mark(meta: &LoroMap) -> bool {
    let kind = string(meta, "k");
    kind != "p" && group_kind(&kind).is_none()
}

pub fn is_table(meta: &LoroMap) -> bool {
    string(meta, "k") == "tbl"
}

fn group_kind(kind: &str) -> Option<GroupKind> {
    Some(match kind {
        "tbl" => GroupKind::Table,
        "tr" => GroupKind::Row,
        "tc" => GroupKind::Cell,
        "wrap" => GroupKind::Wrap,
        "note" => GroupKind::Note,
        _ => return None,
    })
}

/// Reads a node that holds others, which have been read already.
pub fn read_group(tree: &LoroTree, at: TreeID, id: NodeId, kids: Vec<Block>) -> Result<Block> {
    let meta = tree.get_meta(at)?;
    let kind = group_kind(&string(&meta, "k")).ok_or_else(|| Error::Edit("a table is missing".into()))?;
    Ok(Block::Group(Arc::new(Group {
        id,
        kind,
        attrs: string(&meta, "a"),
        props: meta_props(&meta),
        shell: string(&meta, "s"),
        tail: string(&meta, "e"),
        kids,
    })))
}

/// Reads blocks that live inside a stored object, such as the text of a text box.
///
/// They can be shown but not edited, since they are not in the store. Their ids lie far above those
/// of the document: `nth` keeps the ones of different boxes apart.
pub fn read_aside(xml: &str, nth: u32) -> Result<Vec<Block>> {
    let source: Arc<str> = format!("<x>{xml}</x>").into();
    let src = Parsed { root: crate::xml::parse_fragment(&source)?, source };
    let doc = new_doc();
    let tree = doc.get_tree("aside");
    import_blocks(&tree, TreeParentId::Root, &src.root, &src, &mut |_, _| {})?;
    doc.commit();
    let mut ids = Ids { next: (1 << 63) | (u64::from(nth) << 24), ..Ids::default() };
    let mut out = Vec::new();
    for at in tree.children(TreeParentId::Root).unwrap_or_default() {
        out.push(read_block(&tree, 0, at, &mut ids, &mut |at, id| Ok(Arc::new(read_para(&tree, at, id)?)))?);
    }
    Ok(out)
}

// --- The model into the store -----------------------------------------------------------------

/// Makes the children of `parent` equal to `want`, given that they now read as `now`.
///
/// Undo works this way: it puts back exactly what was there, touching only what differs.
pub fn morph(
    tree: &LoroTree,
    story: usize,
    parent: TreeParentId,
    now: &[Block],
    want: &[Block],
    ids: &mut Ids,
) -> Result<()> {
    let mut old: HashMap<NodeId, &Block> = now.iter().map(|b| (b.id(), b)).collect();
    let node =
        |ids: &Ids, id: NodeId| ids.place(id).map(|p| p.1).ok_or_else(|| Error::Edit("a node is missing".into()));
    let keep: std::collections::HashSet<NodeId> = want.iter().map(Block::id).collect();
    // Asked from the tree, since one that goes back to another place may have a new node there already.
    if now.iter().any(|b| !keep.contains(&b.id())) {
        let gone = |at: &TreeID| ids.known(*at).is_none_or(|id| !keep.contains(&id));
        for at in tree.children(parent).unwrap_or_default().into_iter().filter(gone) {
            tree.delete(at)?;
        }
    }
    // Where each surviving node stands now, to notice the ones that must move.
    let mut order: Vec<NodeId> = now.iter().map(Block::id).filter(|id| keep.contains(id)).collect();
    for (i, w) in want.iter().enumerate() {
        match old.remove(&w.id()) {
            Some(o) => {
                if order[i] != w.id() {
                    let from = order.iter().position(|id| *id == w.id()).expect("kept nodes are in the list");
                    order.remove(from);
                    order.insert(i, w.id());
                    tree.mov_to(node(ids, w.id())?, parent, i)?;
                }
                if !o.same(w) {
                    morph_block(tree, story, node(ids, w.id())?, Some(o), w, ids)?;
                }
            }
            None => {
                let at = tree.create_at(parent, i)?;
                ids.bind(w.id(), story, at);
                order.insert(i, w.id());
                morph_block(tree, story, at, None, w, ids)?;
            }
        }
    }
    Ok(())
}

fn morph_block(
    tree: &LoroTree,
    story: usize,
    at: TreeID,
    now: Option<&Block>,
    want: &Block,
    ids: &mut Ids,
) -> Result<()> {
    let meta = tree.get_meta(at)?;
    let put = |key: &str, value: &str| -> Result<()> {
        match (value.is_empty(), string(&meta, key) == value) {
            (_, true) => {}
            (true, _) => meta.delete(key)?,
            (false, _) => meta.insert(key, value)?,
        }
        Ok(())
    };
    let set_props = |want: &Props| -> Result<()> {
        let now = meta_props(&meta);
        for (k, _) in now.iter().filter(|(k, _)| !want.has(k)) {
            meta.delete(&format!("p.{k}"))?;
        }
        for (k, v) in want.iter().filter(|(k, v)| now.get(k) != Some(v)) {
            meta.insert(&format!("p.{k}"), v)?;
        }
        Ok(())
    };
    match want {
        Block::Para(p) => {
            put("k", "p")?;
            put("a", &p.attrs)?;
            set_props(&p.props)?;
            let text = match now {
                Some(_) => text_of(tree, at)?,
                None => meta.insert_container("t", LoroText::new())?,
            };
            let old = match now {
                Some(Block::Para(o)) => items_of(o, 0),
                _ => Vec::new(),
            };
            morph_text(&text, &old, &items_of(p, 0))
        }
        Block::Group(g) => {
            put(
                "k",
                match g.kind {
                    GroupKind::Table => "tbl",
                    GroupKind::Row => "tr",
                    GroupKind::Cell => "tc",
                    GroupKind::Wrap => "wrap",
                    GroupKind::Note => "note",
                },
            )?;
            put("a", &g.attrs)?;
            put("s", &g.shell)?;
            put("e", &g.tail)?;
            set_props(&g.props)?;
            let old = match now {
                Some(Block::Group(o)) => &o.kids[..],
                _ => &[],
            };
            morph(tree, story, at.into(), old, &g.kids, ids)
        }
        Block::Raw(r) => put("k", "raw").and_then(|()| put("s", &r.xml)),
        Block::Section(r) => put("k", "sect").and_then(|()| put("s", &r.xml)),
    }
}

fn morph_text(text: &LoroText, old: &[Item], new: &[Item]) -> Result<()> {
    let bare = |i: &Item| (i.ch, i.obj.clone());
    if old.len() == new.len() && old.iter().zip(new).all(|(a, b)| bare(a) == bare(b)) {
        // Only the formatting differs.
        let keys: std::collections::BTreeSet<&str> =
            old.iter().chain(new).flat_map(|i| i.props.iter().map(|(k, _)| k)).collect();
        for key in keys {
            let mut at = 0;
            let changes = old.iter().zip(new).map(|(a, b)| (a.props.get(key) != b.props.get(key), b.props.get(key)));
            for ((changed, value), n) in lengths(changes) {
                match value {
                    Some(v) if changed => text.mark(at..at + n, key, v)?,
                    None if changed => text.unmark(at..at + n, key)?,
                    _ => {}
                }
                at += n;
            }
        }
        return Ok(());
    }
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    if old.len() > head + tail {
        text.delete(head, old.len() - head - tail)?;
    }
    put_items(text, head, &new[head..new.len() - tail])
}

/// Equal neighbours with how many there are.
fn lengths<T: PartialEq>(it: impl Iterator<Item = T>) -> Vec<(T, usize)> {
    let mut out: Vec<(T, usize)> = Vec::new();
    for v in it {
        match out.last_mut() {
            Some(l) if l.0 == v => l.1 += 1,
            _ => out.push((v, 1)),
        }
    }
    out
}

/// Paragraph content from `at` onwards, one item per character.
pub fn items_of(p: &Para, at: usize) -> Vec<Item> {
    let mut chars = p.text.chars();
    let mut out = Vec::new();
    for r in &p.runs {
        out.extend(chars.by_ref().take(r.len).map(|ch| Item { ch, props: r.props.clone(), obj: r.obj.clone() }));
    }
    out.split_off(at.min(out.len()))
}

// --- The model into XML ---------------------------------------------------------------------

pub fn write_para(p: &Para, out: &mut String) {
    if p.props.is_empty() && p.is_empty() {
        let _ = write!(out, "<w:p{}/>", p.attrs);
        return;
    }
    let _ = write!(out, "<w:p{}>", p.attrs);
    if !p.props.is_empty() {
        let _ = write!(out, "<w:pPr>{}</w:pPr>", order::join(&p.props, order::PPR));
    }
    let mut rest = p.text.as_str();
    let pieces = p.runs.iter().map(|r| {
        let end = rest.char_indices().nth(r.len).map_or(rest.len(), |(i, _)| i);
        let (piece, tail) = rest.split_at(end);
        rest = tail;
        (r, piece)
    });
    write_items(pieces, out);
    out.push_str("</w:p>");
}

/// Writes a block. `verbatim` may return the original source of a node that has not changed.
pub fn write_block<'a>(b: &Block, verbatim: &impl Fn(&Block) -> Option<&'a str>, out: &mut String) {
    if let Some(src) = verbatim(b) {
        out.push_str(src);
        return;
    }
    let g = match b {
        Block::Para(p) => return write_para(p, out),
        Block::Raw(r) | Block::Section(r) => return out.push_str(&r.xml),
        Block::Group(g) => g,
    };
    let props = |name: &str, order: &[&str], out: &mut String| {
        if !g.props.is_empty() {
            let _ = write!(out, "<{name}>{}</{name}>", order::join(&g.props, order));
        }
    };
    let close = match g.kind {
        GroupKind::Table => {
            let _ = write!(out, "<w:tbl{}>", g.attrs);
            props("w:tblPr", order::TBLPR, out);
            out.push_str(&g.shell);
            "</w:tbl>".to_string()
        }
        GroupKind::Row => {
            let _ = write!(out, "<w:tr{}>{}", g.attrs, g.shell);
            props("w:trPr", order::TRPR, out);
            "</w:tr>".to_string()
        }
        GroupKind::Cell => {
            let _ = write!(out, "<w:tc{}>", g.attrs);
            props("w:tcPr", order::TCPR, out);
            "</w:tc>".to_string()
        }
        GroupKind::Note => {
            let _ = write!(out, "<{}{}>", g.shell, g.attrs);
            format!("</{}>", g.shell)
        }
        GroupKind::Wrap => {
            out.push_str(&g.shell);
            g.tail.clone()
        }
    };
    // Second properties of a table stood before its grid.
    let stray = |k: &&Block| matches!(k, Block::Raw(r) if g.kind == GroupKind::Table && r.xml.starts_with("<w:tblPr"));
    let strays = g.kids.iter().take_while(stray).count();
    if strays > 0 {
        let at = out.len() - g.shell.len();
        let grid = out.split_off(at);
        g.kids[..strays].iter().for_each(|k| write_block(k, verbatim, out));
        out.push_str(&grid);
    }
    for k in &g.kids[strays..] {
        write_block(k, verbatim, out);
    }
    out.push_str(&close);
}
