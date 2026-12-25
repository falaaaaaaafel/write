//! Writes tables of contents and lists of figures in the form that Word gives them. Only the lines that are out of
//! date are written anew.
use crate::{
    Editor, Error, Pos, Result, Snapshot, StyleDraft,
    boxes::read_para,
    field::{Bookmark, Field, Mark},
    format::{Formats, Tab, TabAlign, leader_name, tab},
    fresh::{Boxed, Moved},
    marks::{Free, marks_of},
    model::{Block, IdMap, NodeId, ObjKind, Para, Props},
    numbering::Suffix,
    order, page,
    refs::Refs,
    store::items_of,
    toc::{Entry, HYPHEN, Plan},
    xml::{El, Node},
};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

/// What is not written as a letter.
const SIGNS: [char; 3] = ['\t', '\n', HYPHEN];

/// A table that is not as it should be.
pub(crate) struct Table {
    field: Field<Pos>,
    plan: Plan,
    pub entries: Vec<Entry>,
    lines: Vec<Line>,
    /// For each entry the line that says it already.
    kept: Vec<Option<usize>>,
}

/// A line that is there now.
#[derive(Debug)]
struct Line {
    para: NodeId,
    /// What it says without the page, and with no more than one blank at a time.
    text: String,
    /// The level that its style is for.
    level: Option<usize>,
    /// Whether it shows a page, and the paragraph that this is of.
    page: bool,
    to: Option<NodeId>,
}

fn squeeze(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ").replace(HYPHEN, "-")
}

/// The blocks around both paragraphs, if these stand side by side.
fn around(blocks: &[Block], a: NodeId, b: NodeId) -> Option<&[Block]> {
    let at = |id: NodeId| blocks.iter().position(|k| k.id() == id);
    if let (Some(from), Some(to)) = (at(a), at(b)) {
        return blocks.get(from..=to);
    }
    match blocks.iter().find(|k| k.holds(a))? {
        Block::Group(g) => around(&g.kids, a, b),
        _ => None,
    }
}

/// Whether a section ends between the first and the last of some blocks. Its setup must not go with a line.
fn holds_section(blocks: &[Block]) -> bool {
    let inner = blocks.get(1..blocks.len().saturating_sub(1)).unwrap_or_default();
    inner.iter().any(|b| b.find_para(&mut |p| p.props.has("sectPr").then_some(())).is_some())
}

impl Snapshot {
    /// Why the lines of a table are never written anew, if that is so.
    pub fn table_stays(&self, f: &Field<Pos>) -> Option<Stays> {
        let blocks = around(&self.body().blocks, f.range.start.para, f.range.end.para);
        match f.locked {
            true => Some(Stays::Locked),
            false => blocks.is_some_and(holds_section).then_some(Stays::HoldsSection),
        }
    }
}

/// Why a table stays as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stays {
    Locked,
    HoldsSection,
}

impl Line {
    fn read(refs: &Refs, p: &Para, range: Range<usize>) -> Option<Line> {
        let page = p.fields().into_iter().rfind(|f| f.name() == "PAGEREF" && range.contains(&f.range.start));
        let text = squeeze(&p.plain_in(range.start..page.as_ref().map_or(range.end, |f| f.range.start)));
        let to = page.as_ref().and_then(|f| Some(refs.marked(f.parts().arg()?)?.start.para));
        let style = refs.formats.style_of(&p.props);
        let level = refs.formats.info(&style).and_then(|s| s.name.to_lowercase().strip_prefix("toc ")?.parse().ok());
        let page = page.is_some();
        (!text.is_empty() || page).then_some(Line { para: p.id, text, level, page, to })
    }

    fn says(&self, e: &Entry, plan: &Plan) -> bool {
        let level = plan.of_figures || self.level.is_none_or(|l| l == e.level);
        let to = e.page.as_ref().map(|_| e.about.start.para);
        level && self.to == to && self.text == squeeze(&(e.text() + &e.before_page(plan)))
    }
}

impl Table {
    /// `None` for a table that is as it should be, or that has to stay as it is. With `whole` all lines are
    /// written anew.
    pub fn stale(refs: &Refs, snap: &Snapshot, n: usize, whole: bool) -> Option<Table> {
        let field = refs.fields()[n].clone();
        let plan = Plan::read(&refs.codes[n])?;
        let (head, tail) = (field.range.start.para, field.range.end.para);
        let place = |pos| refs.place(pos);
        let nested = refs.fields().iter().enumerate().any(|(i, f)| {
            i != n && place(f.range.start) < place(field.range.start) && place(field.range.end) <= place(f.range.end)
        });
        // What a tracked change took out stays as it was.
        let struck = snap.para(head).is_some_and(|p| p.struck(field.range.start.at));
        if field.locked || struck || nested || field.result.start.para != head || snap.body().para(head).is_none() {
            return None;
        }
        let blocks = around(&snap.body().blocks, head, tail)?;
        if holds_section(blocks) {
            return None;
        }
        let entries = refs.table(n)?;
        let mut lines = Vec::new();
        for b in blocks {
            let Block::Para(p) = b else { continue };
            let start = if p.id == head { field.result.start.at } else { 0 };
            let end = if p.id == tail { field.result.end.at } else { p.len() };
            lines.extend(Line::read(refs, p, start..end));
        }
        let kept = match whole {
            true => vec![None; entries.len()],
            false => keep(&lines, &entries, head, &plan),
        };
        let is_fresh = match entries.is_empty() {
            // What it says then is up to the program that said it.
            true => !whole && !lines.is_empty() && !lines.iter().any(|l| l.page),
            false => kept.iter().flatten().count() == entries.len().max(lines.len()),
        };
        (!is_fresh).then_some(Table { field, plan, entries, lines, kept })
    }

    /// The paragraphs that it begins and ends in.
    pub fn ends(&self) -> [NodeId; 2] {
        [self.field.range.start.para, self.field.range.end.para]
    }

    /// The paragraphs whose fields need no look, because they are written anew.
    pub fn loses(&self) -> impl Iterator<Item = NodeId> {
        let kept: HashSet<usize> = self.kept.iter().flatten().copied().collect();
        self.lines.iter().enumerate().filter(move |(i, _)| !kept.contains(i)).map(|(_, l)| l.para)
    }
}

/// Which lines can stay for which entries: as many as go in the same order.
fn keep(lines: &[Line], entries: &[Entry], head: NodeId, plan: &Plan) -> Vec<Option<usize>> {
    let mut out = vec![None; entries.len()];
    let (mut from, mut first) = (0, 0);
    // The first line holds the beginning of the field, so it can only be the first entry.
    if lines.first().is_some_and(|l| l.para == head) {
        if entries.first().is_some_and(|e| lines[0].says(e, plan)) {
            out[0] = Some(0);
        }
        (from, first) = (1, 1);
    }
    let mut known: HashMap<Option<NodeId>, Vec<usize>> = HashMap::new();
    for (i, l) in lines.iter().enumerate().skip(first) {
        known.entry(l.to).or_default().push(i);
    }
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (j, e) in entries.iter().enumerate().skip(from) {
        let to = e.page.as_ref().map(|_| e.about.start.para);
        let Some(all) = known.get_mut(&to) else { continue };
        if let Some(at) = all.iter().position(|i| lines[*i].says(e, plan)) {
            pairs.push((j, all.remove(at)));
        }
    }
    // The longest row of them in which the lines go up.
    let (mut ends, mut before): (Vec<usize>, Vec<Option<usize>>) = (Vec::new(), vec![None; pairs.len()]);
    for (n, (_, line)) in pairs.iter().enumerate() {
        let at = ends.partition_point(|e| pairs[*e].1 < *line);
        before[n] = at.checked_sub(1).map(|a| ends[a]);
        match ends.get_mut(at) {
            Some(e) => *e = n,
            None => ends.push(n),
        }
    }
    let mut next = ends.last().copied();
    while let Some(n) = next {
        out[pairs[n].0] = Some(pairs[n].1);
        next = before[n];
    }
    out
}

/// What the lines of a table have in common.
struct Look<'a> {
    plan: &'a Plan,
    /// How wide the text is here, in points.
    room: f32,
    /// What the lines say about what fills the space before the pages, if they do not leave it to their styles.
    leader: Option<Option<char>>,
    styles: HashMap<usize, Style>,
    /// How far in the lines of each level are, and the least room after a number, in points.
    steps: Vec<f32>,
    gap: f32,
    link: Option<Arc<str>>,
}

#[derive(Clone)]
struct Style {
    id: Arc<str>,
    size: f32,
    /// Where the lines start and where they go on, in points.
    first: f32,
    left: f32,
    /// The place that it has for the page already.
    tab: Option<Tab>,
}

/// The stop for the pages, out of those of a line.
fn for_pages(tabs: impl IntoIterator<Item = Tab>) -> Option<Tab> {
    tabs.into_iter().find(|t| t.align == TabAlign::Right)
}

/// What fills the space before the pages by what the lines say themselves, and not only their styles.
fn own_leader(snap: &Snapshot, mut lines: impl Iterator<Item = NodeId>) -> Option<Option<char>> {
    let own = |id| for_pages(snap.para(id)?.props.el("tabs")?.els().filter_map(tab));
    lines.find_map(own).map(|t| t.leader)
}

/// What fills the space before the pages, as the lines that are there already show it.
pub(crate) fn leader(formats: &Formats, snap: &Snapshot, lines: &[NodeId]) -> Option<char> {
    let shown = |id: &NodeId| for_pages(formats.para(&snap.para(*id)?.props, None).tabs);
    let shown = || lines.iter().find_map(shown).map_or(Some('.'), |t| t.leader);
    own_leader(snap, lines.iter().copied()).unwrap_or_else(shown)
}

/// About how wide some text is in most fonts, as a part of their size.
fn wide(text: &str) -> f32 {
    let of = |c: char| match c {
        '.' | ',' | ':' | ' ' | '\u{a0}' | '-' | '(' | ')' => 0.27,
        c if c.is_uppercase() => 0.62,
        c if c.is_ascii() => 0.53,
        _ => 1.0,
    };
    text.chars().map(of).sum()
}

fn run(props: Vec<El>, content: El) -> El {
    let mut look = El::new("w:rPr");
    props.into_iter().for_each(|p| order::place(&mut look, p, order::RPR));
    El::new("w:r").child(look).child(content)
}

fn text(t: &str) -> El {
    El::new("w:t").with("xml:space", "preserve").text_child(t)
}

fn mark(kind: &str) -> El {
    El::new("w:fldChar").with("w:fldCharType", kind)
}

impl Look<'_> {
    /// Where the text goes on after a number, in twips: where the lines of some level start, or else right after it.
    fn past(&self, style: &Style, label: &str) -> u32 {
        let least = style.first + wide(label) * style.size + self.gap;
        let step = self.steps.iter().copied().filter(|s| *s > least).min_by(f32::total_cmp);
        (step.unwrap_or(least) * 20.0).round() as u32
    }

    /// A line as Word writes it. `name` is the bookmark that it leads to.
    fn line(&self, e: &Entry, name: &str, page: &str) -> String {
        let style = &self.styles[&style_level(self.plan, e)];
        let plain = || vec![El::new("w:noProof")];
        // On the web there are no pages.
        let paged = || plain().into_iter().chain(self.plan.web.then(|| El::new("w:webHidden"))).collect::<Vec<_>>();
        let linked = || {
            let style = self.link.as_ref().filter(|_| self.plan.links);
            style.map(|s| El::new("w:rStyle").with("w:val", s)).into_iter().chain(plain()).collect::<Vec<_>>()
        };
        let mut line = Vec::new();
        let mut tabs = El::new("w:tabs");
        let mut stop = |kind: &str, at: u32, leader: Option<&str>| {
            let e = El::new("w:tab").with("w:val", kind);
            let e = if let Some(l) = leader { e.with("w:leader", l) } else { e };
            tabs.kids.push(Node::El(e.with("w:pos", at.to_string())));
        };
        if let Some((label, suffix)) = &e.label {
            // Also when nothing stands after the number in the heading.
            let space = if *suffix == Suffix::Tab { "" } else { " " };
            line.push(run(linked(), text(&format!("{label}{space}"))));
            if *suffix == Suffix::Tab {
                line.push(run(plain(), El::new("w:tab")));
                if style.tab.is_none() {
                    stop("left", self.past(style, label), None);
                }
            }
        }
        for (said, props) in &e.title {
            let own: Vec<El> = props.iter().filter_map(|(k, _)| props.el(k)).collect();
            for part in said.split_inclusive(SIGNS) {
                let words = part.trim_end_matches(SIGNS);
                if !words.is_empty() {
                    line.push(run(linked().into_iter().chain(own.clone()).collect(), text(words)));
                }
                match part.chars().next_back() {
                    Some('\t') => line.push(run(plain(), El::new("w:tab"))),
                    Some('\n') => line.push(run(plain(), El::new("w:br"))),
                    Some(HYPHEN) => {
                        line.push(run(linked().into_iter().chain(own.clone()).collect(), El::new("w:noBreakHyphen")));
                    }
                    _ => {}
                }
            }
        }
        if let Some(ahead) = &e.page {
            match &self.plan.between {
                Some(sign) => line.push(run(paged(), text(sign))),
                None => line.push(run(paged(), El::new("w:tab"))),
            }
            if !ahead.is_empty() {
                line.push(run(paged(), text(ahead)));
            }
            let code =
                El::new("w:instrText").with("xml:space", "preserve").text_child(&format!(" PAGEREF {name} \\h "));
            for part in [mark("begin"), code, mark("separate"), text(page), mark("end")] {
                line.push(run(paged(), part));
            }
            let leader = self.leader.unwrap_or_else(|| style.tab.map_or(Some('.'), |t| t.leader));
            if self.plan.between.is_none() && style.tab.is_none_or(|t| t.leader != leader) {
                let edge = ((self.room * 20.0).round() as u32).saturating_sub(10);
                let at = style.tab.map_or(edge, |t| (t.at * 20.0).round() as u32);
                stop("right", at, leader.and_then(leader_name));
            }
        }
        let mut props = El::new("w:pPr").child(El::new("w:pStyle").with("w:val", &style.id));
        if !tabs.kids.is_empty() {
            props = props.child(tabs);
        }
        let mut out = El::new("w:p").child(props.child(El::new("w:rPr").child(El::new("w:noProof"))));
        match self.plan.links {
            true => {
                let link = El::new("w:hyperlink").with("w:anchor", name).with("w:history", "1");
                out = out.child(line.into_iter().fold(link, El::child));
            }
            false => out = line.into_iter().fold(out, El::child),
        }
        out.to_string()
    }
}

/// The level whose style an entry goes by. Captions have one for all of them.
fn style_level(plan: &Plan, e: &Entry) -> usize {
    if plan.of_figures { 0 } else { e.level.min(9) }
}

/// What a table without entries says, in the words of Word.
fn nothing(figures: bool) -> String {
    let what = if figures { "figures" } else { "contents" };
    format!("No table of {what} entries found.")
}

impl Editor<'_> {
    /// Brings a table up to date. `names` are the bookmarks that its entries lead to and `pages` the pages that these
    /// are on. `out` tells what was moved since the table was read.
    pub(crate) fn write_table(
        &mut self,
        formats: &Formats,
        t: &Table,
        names: &[String],
        pages: &[String],
        out: &mut Vec<Moved>,
    ) -> Result<()> {
        let (begin, mut end) = self.unfold(&t.field, out)?;
        let head = begin.para;
        if t.entries.is_empty() {
            return self.write_nothing(t, begin, end, out);
        }
        // What comes after the table is no part of the last line.
        let last = t.lines.last().is_some_and(|l| l.para == end.para);
        let stays = end.para != head && last && t.kept.last() == Some(&Some(t.lines.len() - 1));
        if end.para == head || last && !stays {
            let new = self.split(end)?;
            out.push(Moved::Rest { from: end, to: new });
            end = new;
            // A paragraph with nothing but the mark does not look like a line.
            let rest = self.para(end.para)?;
            let style = formats.info(&formats.style_of(&rest.props)).map(|s| s.name.to_lowercase());
            let of_table = style.is_some_and(|s| s.starts_with("toc ") || s == "table of figures");
            if (of_table || t.lines.is_empty()) && rest.plain().trim().is_empty() {
                let section = rest.props.get("sectPr").map(|s| ("sectPr".to_string(), s.to_string()));
                self.set_props(end.para, &section.into_iter().collect())?;
            }
        }
        let look = self.look(formats, t, head)?;
        let lines: Vec<String> =
            t.entries.iter().zip(names.iter().zip(pages)).map(|(e, (name, page))| look.line(e, name, page)).collect();
        let gone: Vec<NodeId> = t.loses().filter(|p| *p != head).collect();
        for para in &gone {
            self.remove(*para)?;
        }
        // The first line is where the field begins, except when that has a paragraph for itself.
        let slot = t.lines.first().is_none_or(|l| l.para == head);
        if slot && t.kept[0].is_none() {
            let new = read_para(&lines[0]).ok_or_else(|| Error::Edit("a line of the table is not valid".into()))?;
            let old = self.para(head)?;
            self.delete_in(head, begin.at..usize::MAX)?;
            let left = self.para(head)?.len();
            self.insert_items(begin, &items_of(&new, 0))?;
            self.set_props(head, &new.props.with("sectPr", old.props.get("sectPr")))?;
            out.push(Moved::Text { at: begin, old: old.len() - left, new: new.len() });
        }
        let (mut before, mut waiting) = (head, String::new());
        let mut now = if slot { vec![head] } else { Vec::new() };
        for (n, line) in lines.iter().enumerate().skip(usize::from(slot)) {
            match t.kept[n] {
                Some(k) => {
                    if !waiting.is_empty() {
                        now.extend(self.insert_xml(before, true, &std::mem::take(&mut waiting))?);
                    }
                    before = t.lines[k].para;
                    now.push(before);
                }
                None => waiting += line,
            }
        }
        if !waiting.is_empty() {
            now.extend(self.insert_xml(before, true, &waiting)?);
        }
        // What was in a line that went is now best looked for in the one that is in its place.
        let gone: HashSet<NodeId> = gone.into_iter().collect();
        for (n, l) in t.lines.iter().enumerate().filter(|(_, l)| gone.contains(&l.para)) {
            let to = now.get(n).or(now.last()).map_or(begin, |para| Pos { para: *para, at: 0 });
            out.push(Moved::Gone { para: l.para, to });
        }
        debug_assert!(self.para(end.para).is_ok());
        Ok(())
    }

    fn write_nothing(&mut self, t: &Table, begin: Pos, end: Pos, out: &mut Vec<Moved>) -> Result<()> {
        for para in t.lines.iter().map(|l| l.para).filter(|p| *p != begin.para && *p != end.para) {
            self.remove(para)?;
            out.push(Moved::Gone { para, to: begin });
        }
        if end.para != begin.para {
            self.delete_in(end.para, 0..end.at)?;
            out.push(Moved::Text { at: Pos { at: 0, ..end }, old: end.at, new: 0 });
        }
        let to = if end.para == begin.para { end.at } else { self.para(begin.para)?.len() };
        self.delete_in(begin.para, begin.at..to)?;
        let bold: Props = ["b", "bCs", "noProof"].map(|k| (k.to_string(), format!("<w:{k}/>"))).into_iter().collect();
        let new = self.insert_text(begin, &nothing(t.plan.of_figures), Some(&bold))?;
        out.push(Moved::Text { at: begin, old: to - begin.at, new: new.at - begin.at });
        Ok(())
    }

    /// Gives a field its marks each on their own, since what it shows can have several paragraphs then. Returns where
    /// that begins and ends.
    fn unfold(&mut self, f: &Field<Pos>, out: &mut Vec<Moved>) -> Result<(Pos, Pos)> {
        let at = Moved::mark(out, f.range.start);
        let close = Moved::mark(out, f.result.end);
        let obj = self.para(at.para)?.run_at(at.at).and_then(|r| r.obj.clone());
        let Some(obj) = obj.filter(|o| matches!(o.mark(), Some(Mark::Simple { .. }))) else {
            let result = Moved::through(out, f.result.start)..close;
            let here = Field { range: at..Moved::through(out, f.range.end), result, ..f.clone() };
            let begin = self.room(&here, out)?;
            // It can have got the mark before its result just now.
            let end = if close.para == begin.para { Pos { at: close.at.max(begin.at), ..begin } } else { close };
            return Ok((begin, end));
        };
        let sign = |kind: &str| mark(kind).to_string();
        let code = El::new("w:instrText").with("xml:space", "preserve").text_child(&f.code).to_string();
        let empty = obj.kind != ObjKind::Open;
        if !empty {
            self.take_object(close)?;
            self.insert_object(close, ObjKind::InRun, &sign("end"))?;
        }
        self.take_object(at)?;
        let mut begin = at;
        for xml in [sign("begin"), code, sign("separate")] {
            begin = self.insert_object(begin, ObjKind::InRun, &xml)?;
        }
        if empty {
            self.insert_object(begin, ObjKind::InRun, &sign("end"))?;
        }
        out.push(Moved::Text { at, old: 1, new: 3 + usize::from(empty) });
        Ok((begin, if empty { begin } else { Pos { at: close.at + 2, ..close } }))
    }

    /// The styles and measures of a table, which the document gets when it does not have them yet.
    fn look<'a>(&mut self, formats: &'a Formats, t: &'a Table, head: NodeId) -> Result<Look<'a>> {
        let mut styles = HashMap::new();
        for level in t.entries.iter().map(|e| style_level(&t.plan, e)).collect::<HashSet<_>>() {
            let name = if level == 0 { "table of figures".to_string() } else { format!("toc {level}") };
            styles.insert(level, self.toc_style(formats, &name, level)?);
        }
        let link = match t.plan.links {
            true => self.usual_style("Hyperlink")?,
            false => None,
        };
        // Word takes 11 points for each level that has no style yet.
        let step = |n: usize| match (styles.get(&n), formats.named(&format!("toc {n}"))) {
            (Some(s), _) => s.left,
            (None, Some(s)) => formats.para_over(&s.id, None, &Props::default()).left,
            (None, None) => 11.0 * (n - 1) as f32,
        };
        let steps = (1..=9).map(step).collect();
        let gap = formats.run("", None, &Props::default()).size;
        let snap = self.snapshot().clone();
        let leader = own_leader(&snap, std::iter::once(head).chain(t.lines.iter().map(|l| l.para)));
        Ok(Look { plan: &t.plan, room: page::text_width(&snap, head), leader, styles, steps, gap, link })
    }

    fn toc_style(&mut self, f: &Formats, name: &str, level: usize) -> Result<Style> {
        let of = |id: Arc<str>, (para, run): (crate::format::ParaFormat, crate::format::CharFormat)| Style {
            id,
            size: run.size,
            first: para.left + para.first,
            left: para.left,
            tab: for_pages(para.tabs.iter().copied()),
        };
        if let Some(s) = f.named(name) {
            let none = Props::default();
            return Ok(of(s.id.clone(), (f.para_over(&s.id, None, &none), f.run(&s.id, None, &none))));
        }
        let mut d = StyleDraft::usual(f, name).ok_or_else(|| Error::Edit(format!("there is no style “{name}”")))?;
        // Each level stands further in, by as much as the letters are high.
        if level > 1 {
            let left = (d.look(f).1.size * 20.0).round() as usize * (level - 1);
            d.para = d.para.with("ind", Some(&format!("<w:ind w:left=\"{left}\"/>")));
        }
        let look = d.look(f);
        Ok(of(self.keep_style(&d)?, look))
    }

    /// Gives the places that tables lead to a name each, and returns these. What has one already keeps it.
    pub(crate) fn name_places(
        &mut self,
        refs: &Refs,
        tables: &[Table],
        boxes: &mut Boxed,
        out: &mut Vec<Moved>,
    ) -> Result<Vec<Vec<String>>> {
        let mut known: IdMap<Vec<Bookmark>> = IdMap::default();
        for m in refs.marks().filter(|m| m.name.to_ascii_lowercase().starts_with("_toc")) {
            known.entry(m.range.start.para).or_default().push(m.clone());
        }
        known.values_mut().for_each(|all| all.sort_by(|a, b| a.name.cmp(&b.name)));
        let mut new: Vec<(Bookmark, u64)> = Vec::new();
        let mut free: Option<Free> = None;
        let mut names = Vec::new();
        for t in tables {
            let mut of_table = Vec::new();
            for e in &t.entries {
                let about = &e.about;
                let fits = |r: &Range<Pos>| {
                    let around = r.start.at <= about.start.at && about.end.at <= r.end.at;
                    around || (about.start.at..about.end.at).contains(&r.start.at)
                };
                let all = known.entry(about.start.para).or_default();
                if let Some(m) = all.iter().find(|m| fits(&m.range)) {
                    of_table.push(m.name.clone());
                    continue;
                }
                let free = free.get_or_insert_with(|| Free::new(self.snapshot(), "_Toc"));
                let (name, id) = free.take();
                let mark = Bookmark { name, range: about.clone() };
                of_table.push(mark.name.clone());
                all.push(mark.clone());
                new.push((mark, id));
            }
            names.push(of_table);
        }
        // From the end on, so that the places of those before stay the same.
        new.sort_by_key(|(m, _)| std::cmp::Reverse(refs.place(m.range.start)));
        for (m, id) in new {
            let (start, end) = marks_of(&m.name, id);
            if !boxes.wrap(refs, &m.range, &start, &end) {
                self.put_around(&m.range, &start, &end, out)?;
            }
        }
        Ok(names)
    }
}
