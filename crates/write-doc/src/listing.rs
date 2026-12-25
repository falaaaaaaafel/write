//! Making, changing and removing tables of contents, lists of figures, indexes and tables of authorities.
use crate::{
    Editor, Moved, Pos, Result, Selection, Snapshot, StyleDraft,
    authorities::{AuthorityPlan, category},
    citing::is_source_list,
    contents::leader,
    field::{Field, field_items},
    format::{Formats, leader_name},
    index::IndexPlan,
    lists::list_props,
    model::{Block, Group, GroupKind, NodeId, Obj, Para, Props},
    page::{Columns, PageChange, Start},
    rows::around,
    section::{Keep, same_pages},
    toc::Plan,
};
use std::{
    ops::{Range, RangeInclusive},
    sync::Arc,
};

/// A table of contents or a list of figures as one asks for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contents {
    pub plan: Plan,
    /// What fills the space before the pages.
    pub leader: Option<char>,
}

impl Contents {
    /// One of the headings down to a level.
    pub fn headings(down_to: usize) -> Contents {
        let headings: Option<RangeInclusive<usize>> = Some(1..=down_to);
        let plan = Plan { headings, outline: true, links: true, web: true, ..Plan::default() };
        Contents { plan, leader: Some('.') }
    }

    /// One of the captions with a label.
    pub fn figures(label: &str) -> Contents {
        let captions = Some(label.split_whitespace().collect::<Vec<_>>().join(" "));
        let plan = Plan { captions, of_figures: true, links: true, web: true, ..Plan::default() };
        Contents { plan, leader: Some('.') }
    }
}

/// An index as one asks for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Index {
    pub plan: IndexPlan,
    /// What fills the space before pages that stand on the right.
    pub leader: Option<char>,
}

/// A table of authorities as one asks for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Authorities {
    pub plan: AuthorityPlan,
    /// What fills the space before the pages.
    pub leader: Option<char>,
}

/// The room between the columns of an index, in points.
const BETWEEN: f32 = 36.0;

/// The name that Word has for the ready-made ones, by which it finds them.
const GALLERY: &str = "Table of Contents";

/// The ready-made table that a paragraph is in, with its title.
fn boxed(blocks: &[Block], para: NodeId) -> Option<&Arc<Group>> {
    let Block::Group(g) = blocks.iter().find(|b| b.holds(para))? else { return None };
    let own = g.kind == GroupKind::Wrap && g.shell.contains(&format!("w:docPartGallery w:val=\"{GALLERY}\""));
    if own { Some(g) } else { boxed(&g.kids, para) }
}

/// Whether a field lists something, such as headings or sources.
pub(crate) fn is_list(f: &Field<Pos>) -> bool {
    is_filled(&f.name()) || is_source_list(&f.code)
}

/// Whether Write fills the lines of a field with this name: a table of contents or of authorities, a list of figures
/// or an index.
pub(crate) fn is_filled(name: &str) -> bool {
    matches!(name, "TOC" | "INDEX" | "TOA")
}

impl Snapshot {
    /// The field of the table of contents or the list of figures at a place in the text. Its title is part of it, but
    /// not the paragraph after it that has nothing of it but its end.
    pub fn table_at(&self, pos: Pos) -> Option<Field<Pos>> {
        self.rows_at(pos, |f| f.name() == "TOC")
    }

    /// The same for all that lists something, such as sources.
    pub(crate) fn list_at(&self, pos: Pos) -> Option<Field<Pos>> {
        self.rows_at(pos, is_list)
    }

    /// The field at a place in the text whose lines Write fills by itself, such as an index.
    pub fn written_at(&self, pos: Pos) -> Option<Field<Pos>> {
        self.rows_at(pos, |f| is_filled(&f.name()))
    }

    /// The field of the index at a place in the text.
    pub fn index_at(&self, pos: Pos) -> Option<Field<Pos>> {
        self.rows_at(pos, |f| f.name() == "INDEX")
    }

    /// The field of the table of authorities at a place in the text.
    pub fn authorities_at(&self, pos: Pos) -> Option<Field<Pos>> {
        self.rows_at(pos, |f| f.name() == "TOA")
    }

    /// An index as it was asked for.
    pub fn index_of(&self, formats: &Formats, f: &Field<Pos>) -> Option<Index> {
        Some(Index { plan: IndexPlan::read(&f.parts())?, leader: self.leader_in(formats, f) })
    }

    /// A table of authorities as it was asked for.
    pub fn authorities_of(&self, formats: &Formats, f: &Field<Pos>) -> Option<Authorities> {
        Some(Authorities { plan: AuthorityPlan::read(&f.parts())?, leader: self.leader_in(formats, f) })
    }

    fn rows_at(&self, pos: Pos, is: impl Fn(&Field<Pos>) -> bool) -> Option<Field<Pos>> {
        let body = self.body();
        let paras = body.paras();
        let order = |id: NodeId| paras.iter().position(|p| p.id == id);
        let here = order(pos.para)?;
        let titled = boxed(&body.blocks, pos.para).map(|g| g.paras().iter().map(|p| p.id).collect::<Vec<_>>());
        let around = |f: &Field<Pos>| {
            let (Some(a), Some(z)) = (order(f.range.start.para), order(f.range.end.para)) else { return false };
            // The name that something else has given to its first line can stand before it.
            let before = here == a && !paras[a].seen_in(pos.at..f.range.start.at.max(pos.at)).is_empty();
            let beside = before || here == z && pos.at > f.range.end.at;
            let empty = a != z && here == z && paras[z].plain_in(0..f.range.end.at).is_empty();
            let titled = titled.as_ref().is_some_and(|t| t.contains(&f.range.start.para));
            (a..=z).contains(&here) && !beside && !empty || titled && here < a
        };
        body.fields().into_iter().find(|f| is(f) && around(f))
    }

    /// The table at a place in the text, as it was asked for.
    pub fn contents_at(&self, formats: &Formats, pos: Pos) -> Option<Contents> {
        let f = self.table_at(pos)?;
        Some(Contents { plan: Plan::read(&f.parts())?, leader: self.leader_in(formats, &f) })
    }

    /// What fills the space before the pages in what a field lists.
    fn leader_in(&self, formats: &Formats, f: &Field<Pos>) -> Option<char> {
        let ids = self.body().paras().into_iter().map(|p| p.id).skip_while(|id| *id != f.range.start.para);
        let mut last = false;
        let lines: Vec<_> = ids.take_while(|id| !std::mem::replace(&mut last, *id == f.range.end.para)).collect();
        leader(formats, self, &lines)
    }
}

/// Whether nothing can be seen in a part of a paragraph.
fn bare(p: &Para, from: usize, to: usize) -> bool {
    p.spans().filter(|(at, r)| *at < to && from < at + r.len).all(|(_, r)| r.obj.as_ref().is_some_and(Obj::is_mark))
}

/// What the paragraph with the beginning of a table says for the lines that it gets.
fn tabs_for(leader: Option<char>) -> String {
    let leader = leader.and_then(leader_name).map(|l| format!(" w:leader=\"{l}\"")).unwrap_or_default();
    format!("<w:tabs><w:tab w:val=\"right\"{leader} w:pos=\"9016\"/></w:tabs>")
}

/// Where whole paragraphs go that are put at a place in the text.
#[derive(Clone, Copy)]
pub(crate) struct Room {
    /// Below the paragraph of the place, and not above it.
    pub after: bool,
    /// They take the place of that paragraph, which has nothing in it.
    instead: bool,
}

impl Editor<'_> {
    /// Makes room for whole paragraphs at a place, outside a field that ends there. An empty one gives way to them, but
    /// not to a title.
    pub(crate) fn make_room(&mut self, at: Pos, titled: bool, moved: &mut Vec<Moved>) -> Result<Room> {
        let p = self.para(at.para)?;
        let own = p.own_start();
        let at = Pos { at: at.at.max(own), ..at };
        let (first, last) = (own == 0 && bare(&p, 0, at.at), bare(&p, at.at, p.len()));
        let ends = p.props.has("sectPr");
        let instead = p.is_empty() && !titled && !ends;
        if !first && !(last && !ends) {
            let to = self.split(at)?;
            moved.push(Moved::Rest { from: at, to });
        }
        Ok(Room { after: !first, instead })
    }

    /// Takes the empty paragraph away that gave way to others. What was there is now at `to`. Returns where the text
    /// goes on.
    pub(crate) fn fill_room(&mut self, at: Pos, room: Room, to: Pos, moved: &mut Vec<Moved>) -> Result<Pos> {
        if room.instead {
            self.remove(at.para)?;
            moved.push(Moved::Gone { para: at.para, to });
        }
        // Behind something at the end of a paragraph nothing moves by itself.
        let stays = room.after && Moved::through(moved, at) == at;
        Ok(if stays { to } else { Moved::through(moved, at) })
    }

    /// Puts a table at a place in the text, between paragraphs. It has no lines until the fields are brought up to
    /// date. Returns where the text goes on.
    pub fn insert_contents(&mut self, at: Pos, c: &Contents, titled: bool, moved: &mut Vec<Moved>) -> Result<Pos> {
        let room = self.make_room(at, titled, moved)?;
        let look = Props::default();
        let tabs = tabs_for(c.leader);
        let table = format!("<w:p><w:pPr>{tabs}</w:pPr></w:p>");
        let xml = match titled {
            true => {
                let style = self.usual_style("TOC Heading")?;
                // Where the style gets the number of a chapter only because it looks like one, the title has none.
                let numbered = style
                    .as_ref()
                    .and_then(|s| StyleDraft::of(self.snapshot(), s))
                    .is_some_and(|d| !d.para.has("numPr") && d.numbered_above(self.snapshot()));
                let mut style = style.map(|s| format!("<w:pStyle w:val=\"{s}\"/>")).unwrap_or_default();
                if numbered {
                    style += &list_props(0, 0);
                }
                format!(
                    "<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val=\"{GALLERY}\"/><w:docPartUnique/></w:docPartObj></w:sdtPr>\
                     <w:sdtContent><w:p><w:pPr>{style}</w:pPr><w:r><w:t>Contents</w:t></w:r></w:p>{table}</w:sdtContent></w:sdt>"
                )
            }
            false => table,
        };
        let new = self.insert_xml(at.para, room.after, &xml)?.pop();
        let head = match new {
            Some(id) if titled => self.paras_in(id)?.pop(),
            other => other,
        };
        // A cell of a table ends with a paragraph, and so does a document.
        if let Some(id) = new.filter(|_| titled)
            && self.neighbour(id, true)?.is_none()
        {
            self.insert_xml(id, true, "<w:p/>")?;
        }
        let Some(head) = head else { return Err(crate::Error::Edit("there is no place for a table".into())) };
        let mut end = self
            .insert_items(Pos { para: head, at: 0 }, &field_items(&self.code_for(&c.plan, None), "", &look, &look))?;
        if let Some(next) = new.filter(|_| titled).map(|id| self.neighbour(id, true)).transpose()?.flatten() {
            let para = if self.is_para(next)? { Some(next) } else { self.paras_in(next)?.first().copied() };
            end = para.map_or(end, |para| Pos { para, at: 0 });
        }
        self.fill_room(at, room, end, moved)
    }

    /// The code for a table, with styles and levels parted as they were, or else as the document parts lists.
    fn code_for(&self, plan: &Plan, was: Option<Plan>) -> String {
        let semicolons = match was.filter(|w| !w.styles.is_empty()) {
            Some(was) => was.semicolons,
            None => {
                let sign = self.setting("listSeparator").and_then(|xml| crate::xml::parse_fragment(&xml).ok());
                sign.is_some_and(|e| e.val() == Some(";"))
            }
        };
        Plan { semicolons, ..plan.clone() }.code()
    }

    /// Asks for something else from the table with this field. Its lines are written anew when the fields are
    /// brought up to date.
    pub fn change_contents(&mut self, f: &Field<Pos>, c: &Contents, moved: &mut Vec<Moved>) -> Result<()> {
        let head = f.range.start.para;
        let p = self.para(head)?;
        self.set_code(head, &f.first_part(p.len()), &self.code_for(&c.plan, Plan::read(&f.parts())), moved)?;
        let props = self.para(head)?.props.with("tabs", Some(&tabs_for(c.leader)));
        self.set_props(head, &props)
    }

    /// Puts an index at a place in the text, between paragraphs. It has no rows until the fields are brought up to
    /// date. Returns where the text goes on.
    pub fn insert_index(&mut self, at: Pos, x: &Index, moved: &mut Vec<Moved>) -> Result<Pos> {
        self.put_index(at, x, moved).map(|r| r.end)
    }

    /// The same, and returns where the index begins as well.
    fn put_index(&mut self, at: Pos, x: &Index, moved: &mut Vec<Moved>) -> Result<Range<Pos>> {
        // Other columns than the text has need sections, which only the text itself has.
        let may = self.is_body(at.para) && self.top(at.para)? == at.para;
        let plan = IndexPlan { columns: x.plan.columns.filter(|n| may || *n == 1), ..x.plan.clone() };
        let columns = match plan.columns.filter(|_| may) {
            Some(1) if self.columns_at(at.para)? == 1 => None,
            columns => columns,
        };
        let room = self.make_room(at, false, moved)?;
        let (look, own) = (Props::default(), format!("<w:p><w:pPr>{}</w:pPr></w:p>", tabs_for(x.leader)));
        let xml = if columns.is_some() { own + "<w:p/><w:p/>" } else { own };
        let new = self.insert_xml(at.para, room.after, &xml)?;
        let Some(head) = new.first().copied() else {
            return Err(crate::Error::Edit("there is no place for an index".into()));
        };
        let mut items = field_items(&plan.code(), "", &look, &look);
        let mut last = None;
        if let (Some(n), [_, rows, tail]) = (columns, &new[..]) {
            last = Some(self.insert_items(Pos { para: *tail, at: 0 }, &items.split_off(items.len() - 1))?);
            self.end_with(head, Start::Continuous)?;
            self.end_with(*rows, Start::Continuous)?;
            self.change_page(*rows, &[PageChange::Columns(Columns::even(n, BETWEEN))])?;
        }
        let end = self.insert_items(Pos { para: head, at: 0 }, &items)?;
        let end = self.fill_room(at, room, last.unwrap_or(end), moved)?;
        Ok(Pos { para: head, at: 0 }..end)
    }

    /// Asks for something else from an index, and returns where that begins now. Its rows are written anew when the
    /// fields are brought up to date.
    pub fn change_index(&mut self, f: &Field<Pos>, x: &Index, moved: &mut Vec<Moved>) -> Result<Pos> {
        let snap = self.snapshot().clone();
        let count = |columns: Option<usize>| columns.unwrap_or(1);
        let (was, now) = (IndexPlan::read(&f.parts()).and_then(|p| p.columns), x.plan.columns);
        // Other columns are other sections around it.
        if count(was) != count(now) || was != now && self.columns_at(f.range.start.para)? > 1 {
            let at = self.remove_contents(f)?;
            return self.put_index(at, x, moved).map(|r| r.start);
        }
        self.change_listing(&snap, f, &x.plan.code(), x.leader, moved).map(|()| f.range.start)
    }

    /// Puts tables of authorities at a place in the text, one below the other. Returns where the text goes on.
    pub fn insert_authorities(&mut self, at: Pos, tables: &[Authorities], moved: &mut Vec<Moved>) -> Result<Pos> {
        let room = self.make_room(at, false, moved)?;
        let look = Props::default();
        let own = |t: &Authorities| format!("<w:p><w:pPr>{}</w:pPr></w:p>", tabs_for(t.leader));
        let new = self.insert_xml(at.para, room.after, &tables.iter().map(own).collect::<String>())?;
        let mut end = at;
        for (t, para) in tables.iter().zip(&new) {
            end = self.insert_items(Pos { para: *para, at: 0 }, &field_items(&t.plan.code(), "", &look, &look))?;
        }
        self.fill_room(at, room, end, moved)
    }

    /// Asks for something else from a table of authorities.
    pub fn change_authorities(&mut self, f: &Field<Pos>, t: &Authorities, moved: &mut Vec<Moved>) -> Result<()> {
        let snap = self.snapshot().clone();
        let was = AuthorityPlan::read(&f.parts()).map(|was| was.category);
        if was != Some(t.plan.category)
            && let Some((para, range)) = snap.title_of(f)
        {
            let (at, name) = (Pos { para, at: range.start }, category(t.plan.category));
            self.replace_text(at, range.end, &name, None)?;
            moved.push(Moved::Text { at, old: range.len(), new: name.chars().count() });
        }
        self.change_listing(&snap, f, &t.plan.code(), t.leader, moved)
    }

    fn change_listing(
        &mut self,
        snap: &Snapshot,
        f: &Field<Pos>,
        code: &str,
        leader: Option<char>,
        moved: &mut Vec<Moved>,
    ) -> Result<()> {
        let head = f.range.start.para;
        let len = self.para(head)?.len();
        self.set_code(head, &f.first_part(len), code, moved)?;
        // The rows say it too, and those that stay have to say it anew.
        let rows = around(&snap.body().blocks, head, f.range.end.para).unwrap_or_default();
        let paras = rows.iter().filter_map(|b| if let Block::Para(p) = b { Some(p) } else { None });
        for p in paras.filter(|p| p.id == head || p.props.has("tabs")) {
            let props = self.para(p.id)?.props.with("tabs", Some(&tabs_for(leader)));
            self.set_props(p.id, &props)?;
        }
        Ok(())
    }

    /// Takes the sections away that end in a list, as those that an index has for its columns do. What comes before
    /// the list is then in one section with what follows it, unless the pages there look different. Returns whether
    /// that is so.
    fn join_around(&mut self, snap: &Snapshot, f: &Field<Pos>) -> Result<bool> {
        let (head, tail) = (f.range.start.para, f.range.end.para);
        let Some(blocks) = around(&snap.body().blocks, head, tail) else { return Ok(false) };
        let ends = |b: &&Block| matches!(b, Block::Para(p) if p.id != tail && p.props.has("sectPr"));
        let ends: Vec<NodeId> = blocks.iter().filter(ends).map(Block::id).collect();
        // The first of them may be that of the text before the list.
        let top = self.top(head)?;
        let begins = f.range.start.at == 0 && self.begins_section(top)?;
        let before = ends.first().copied().filter(|_| !begins);
        for id in ends.iter().filter(|id| Some(**id) != before) {
            self.unite_sections(*id, Keep::Second)?;
        }
        let Some(before) = before else { return Ok(false) };
        let own = self.para(before)?.props.el("sectPr");
        let next = self.section_end(tail)?;
        let mut alike = false;
        self.change_setup(next, |e| {
            alike = own.as_ref().is_some_and(|own| same_pages(own, e));
            Ok(())
        })?;
        if alike {
            self.unite_sections(before, Keep::Second)?;
        }
        Ok(!alike)
    }

    /// Takes a table or an index away, with its title and the sections of its own, and returns where that was.
    pub fn remove_contents(&mut self, f: &Field<Pos>) -> Result<Pos> {
        let snap = self.snapshot().clone();
        if self.join_around(&snap, f)? {
            return self.delete_apart(f.range.start, f.range.end);
        }
        let titled = boxed(&snap.body().blocks, f.range.start.para);
        let whole = |g: &&Arc<Group>| {
            let paras = g.paras();
            paras.iter().any(|p| p.id == f.range.end.para) && !paras.iter().any(|p| p.props.has("sectPr"))
        };
        let gone = match titled.filter(whole) {
            Some(g) => g.id,
            None => {
                let at = self.delete(f.range.start, f.range.end)?;
                let p = self.para(at.para)?;
                if !p.is_empty() || p.props.has("sectPr") {
                    return Ok(at);
                }
                at.para
            }
        };
        // Something has to be left where it was.
        let next = match self.neighbour(gone, true)? {
            Some(id) => id,
            None => match self.insert_xml(gone, true, "<w:p/>")?.pop() {
                Some(id) => id,
                None => return Ok(f.range.start),
            },
        };
        self.remove(gone)?;
        let para = if self.is_para(next)? { Some(next) } else { self.paras_in(next)?.first().copied() };
        Ok(para.map_or(f.range.start, |para| Pos { para, at: 0 }))
    }
}

impl Snapshot {
    /// Whether what is put at a place can have columns of its own, which it cannot in a cell or a box.
    pub fn takes_columns(&self, at: Pos) -> bool {
        self.body().blocks.iter().any(|b| matches!(b, Block::Para(p) if p.id == at.para))
    }

    /// Whether the lists of the document are about other files too, which Write does not read.
    pub fn names_other_files(&self) -> bool {
        self.body().fields().iter().any(|f| f.name() == "RD")
    }

    /// Whether a table or a list can be put at a place: in the text itself, and not in another one.
    pub fn takes_contents(&self, s: Selection) -> bool {
        let fits = |pos: Pos| self.body().para(pos.para).is_some() && self.list_at(pos).is_none();
        fits(s.head) && (s.anchor == s.head || fits(s.anchor))
    }
}
