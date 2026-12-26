//! Links: words that lead to an address, or to another place in the document.
use crate::{
    Editor, Moved, Pos, Result, Selection, Setting, Snapshot, Target,
    field::{Field, Link, LinkTo, leads},
    format::Formats,
    model::{NodeId, Obj, ObjKind, Para, Props},
    store::Item,
    xml::El,
};
use std::ops::Range;

/// Where a new link is to lead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkGoal {
    /// As it was typed.
    Address(String),
    /// The start of the document.
    Top,
    Place(Target),
}

/// The bookmark that every document has for its start.
pub const TOP: &str = "_top";

/// The endings of files that people have beside a document. An address without more than such a name is one of these
/// and nothing on the web.
const FILES: [&str; 12] = ["doc", "docx", "odt", "rtf", "txt", "pdf", "xls", "xlsx", "ppt", "pptx", "png", "jpg"];

/// An address as a link needs it, from what people type.
fn full(typed: &str) -> String {
    let typed = typed.trim();
    let scheme = typed.split_once(':').is_some_and(|(s, _)| {
        s.len() > 1 && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) && !s.contains('.')
    });
    let host = typed.split(['/', '?', '#', ':']).next().unwrap_or_default();
    let ending = host.rsplit_once('.').map_or("", |h| h.1);
    let named = ending.len() > 1 && ending.chars().all(char::is_alphabetic) && !host.contains(char::is_whitespace);
    let file = host == typed && FILES.contains(&ending.to_lowercase().as_str());
    match () {
        () if scheme => typed.into(),
        () if typed.contains('@') && !typed.contains(['/', ' ']) => format!("mailto:{typed}"),
        () if named && !file && !host.starts_with('.') => format!("https://{typed}"),
        () => typed.into(),
    }
}

/// The link around a part of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkHere {
    pub to: LinkTo,
    pub text: String,
    /// The words of the link.
    pub range: Range<Pos>,
}

/// A link with what makes it one.
struct Held {
    link: Link,
    outer: Range<usize>,
    field: Option<Field>,
}

fn held(snap: &Snapshot, part: &str, p: &Para) -> Vec<Held> {
    let fields = p.fields();
    let hold = |link: Link| match fields.iter().find(|f| f.result == link.range && leads(f).is_some()) {
        Some(f) => Held { outer: f.range.clone(), field: Some(f.clone()), link },
        None => Held { outer: link.range.start - 1..link.range.end + 1, field: None, link },
    };
    // References are links too, but not ones that can lead elsewhere.
    let own = |h: &Held| h.field.as_ref().is_none_or(|f| f.name() == "HYPERLINK");
    snap.links(part, p).into_iter().map(hold).filter(own).collect()
}

/// Whether a part of a paragraph has each field, content control and the like in it as a whole.
fn is_whole(p: &Para, part: &Range<usize>) -> bool {
    let (mut depth, mut lowest) = (0, 0);
    for (_, r) in p.spans().filter(|(at, r)| part.start <= *at && at + r.len <= part.end) {
        // Links in it go.
        depth += r.obj.as_ref().filter(|o| !is_link(o)).map_or(0, Obj::nests);
        lowest = lowest.min(depth);
    }
    (depth, lowest) == (0, 0)
}

fn is_link(o: &Obj) -> bool {
    match o.kind {
        ObjKind::Open => o.name() == "w:hyperlink",
        ObjKind::Close => o.xml.starts_with("</w:hyperlink"),
        _ => false,
    }
}

impl Snapshot {
    fn part_with(&self, id: NodeId) -> Option<(&str, &Para)> {
        self.stories.iter().find_map(|s| Some((s.part.as_str(), &**s.para(id)?)))
    }

    /// The link that a selection or a caret is in.
    pub fn link_at(&self, s: Selection) -> Option<LinkHere> {
        let (from, to) = self.ordered(s).filter(|(a, z)| a.para == z.para)?;
        let (part, p) = self.part_with(from.para)?;
        let around = |h: &Held| h.outer.start <= from.at && to.at <= h.outer.end && (from.at < h.outer.end);
        let link = held(self, part, p).into_iter().find(around)?.link;
        let pos = |at: usize| Pos { para: p.id, at };
        let text = p.plain_in(link.range.clone());
        Some(LinkHere { to: link.to, text, range: pos(link.range.start)..pos(link.range.end) })
    }

    /// Whether what is selected can become a link: no field or the like can begin or end in it.
    pub fn can_link(&self, s: Selection) -> bool {
        let Some((from, to)) = self.ordered(s) else { return false };
        let all = self.stories.iter().find(|s| s.para(from.para).is_some()).map(|s| s.paras()).unwrap_or_default();
        let place = |id: NodeId| all.iter().position(|p| p.id == id);
        let (Some(a), Some(z)) = (place(from.para), place(to.para)) else { return false };
        (a..=z).all(|n| {
            let start = if n == a { from.at } else { 0 };
            is_whole(all[n], &(start..if n == z { to.at } else { all[n].len() }))
        })
    }
}

impl Editor<'_> {
    /// Makes what is selected a link, or changes the one that is there. `text` is what it says from then on. At a
    /// caret it is put in, and what cannot be told as text stays. `by` tells what the paragraph looks like. Returns
    /// where the link ends.
    pub fn set_link(
        &mut self,
        s: Selection,
        goal: &LinkGoal,
        text: Option<&str>,
        by: Setting,
        moved: &mut Vec<Moved>,
    ) -> Result<Option<Pos>> {
        let Some((from, to)) = self.snapshot().ordered(s) else { return Ok(None) };
        let (lead, usual) = match goal {
            LinkGoal::Address(a) => (LinkTo::Address(full(a)), a.trim().to_string()),
            LinkGoal::Top => (LinkTo::Bookmark(TOP.into()), "Top of the document".into()),
            LinkGoal::Place(t) => (LinkTo::Bookmark(self.name_target(t, &t.range.clone(), moved)?), t.text.clone()),
        };
        let text = text.map(|t| if t.trim().is_empty() { usual.clone() } else { t.to_string() });
        let (from, to) = (Moved::through(moved, from), Moved::through(moved, to));
        if from.para != to.para {
            return self.link_paras(from, to, &lead, moved).map(Some);
        }
        let id = from.para;
        let snap = self.snapshot().clone();
        let part = snap.part_with(id).map(|p| p.0.to_string()).unwrap_or_default();
        let p = self.para(id)?;
        let around = |h: &Held| h.outer.start <= from.at && to.at <= h.outer.end && from.at < h.outer.end;
        if let Some(h) = held(&snap, &part, &p).into_iter().find(around) {
            let grown = match text.filter(|t| *t != p.plain_in(h.link.range.clone())) {
                Some(t) => self.reword(id, &h.link.range, &t, by, moved)?.at as isize - h.link.range.end as isize,
                None => 0,
            };
            let before = moved.len();
            self.lead_to(id, &h, &lead, moved)?;
            let end = Pos { para: id, at: h.outer.end.saturating_add_signed(grown) };
            return Ok(Some(Moved::through(&moved[before..], end)));
        }
        let end = match text {
            _ if from == to => {
                let text = text.unwrap_or(usual);
                let look = self.typing_props(from)?;
                let end = self.write(from, from.at, &text, Some(&look), by)?;
                moved.push(Moved::Text { at: from, old: 0, new: end.at - from.at });
                end
            }
            Some(t) if t != p.plain_in(from.at..to.at) => self.reword(id, &(from.at..to.at), &t, by, moved)?,
            _ => to,
        };
        self.link_words(id, from.at..end.at, &part, &lead, moved).map(Some)
    }

    /// Puts other words in the place of those in a part of a paragraph. They look like the first one.
    fn reword(
        &mut self,
        id: NodeId,
        part: &Range<usize>,
        text: &str,
        by: Setting,
        moved: &mut Vec<Moved>,
    ) -> Result<Pos> {
        let p = self.para(id)?;
        let from = Pos { para: id, at: part.start };
        let look = p.seen_in(part.clone()).first().and_then(|s| p.run_at(s.0)).map(|r| r.props.clone());
        let end = self.write(from, part.end, text, look.as_ref(), by)?;
        moved.push(Moved::Text { at: from, old: part.len(), new: end.at.saturating_sub(from.at) });
        Ok(end)
    }

    /// Makes a link of the part of each paragraph that is selected.
    fn link_paras(&mut self, from: Pos, to: Pos, lead: &LinkTo, moved: &mut Vec<Moved>) -> Result<Pos> {
        let snap = self.snapshot().clone();
        let Some(story) = snap.stories.iter().find(|s| s.para(from.para).is_some()) else { return Ok(to) };
        let ids = story.paras().into_iter().map(|p| p.id).skip_while(|id| *id != from.para);
        let mut end = to;
        for id in ids {
            let start = if id == from.para { from.at } else { 0 };
            let part = start..if id == to.para { to.at } else { self.para(id)?.len() };
            if !self.para(id)?.plain_in(part.clone()).trim().is_empty() {
                let done = self.link_words(id, part, &story.part, lead, moved)?;
                end = if id == to.para { done } else { end };
            }
            if id == to.para {
                break;
            }
        }
        Ok(end)
    }

    /// Makes a part of a paragraph one link. Those that were in it go.
    fn link_words(
        &mut self,
        id: NodeId,
        part: Range<usize>,
        file: &str,
        lead: &LinkTo,
        moved: &mut Vec<Moved>,
    ) -> Result<Pos> {
        let pos = |at: usize| Pos { para: id, at };
        let snap = self.snapshot().clone();
        let before = moved.len();
        let p = self.para(id)?;
        let inside = |h: &Held| h.outer.start < part.end && part.start < h.outer.end;
        for h in held(&snap, file, &p).into_iter().filter(inside).collect::<Vec<_>>().into_iter().rev() {
            self.unlink(id, &h, moved)?;
        }
        let from = Moved::through(&moved[before..], pos(part.start));
        let to = Moved::through(&moved[before..], pos(part.end));
        let open = self.link_el(id, None, lead)?.to_string();
        let open = format!("{}>", open.trim_end_matches("/>"));
        self.insert_items(to, &[Item::object(ObjKind::Close, "</w:hyperlink>", &Props::default())])?;
        self.insert_items(from, &[Item::object(ObjKind::Open, &open, &Props::default())])?;
        moved.push(Moved::Text { at: to, old: 0, new: 1 });
        moved.push(Moved::Text { at: from, old: 0, new: 1 });
        let look = self.usual_style("Hyperlink")?.map(|s| format!("<w:rStyle w:val=\"{s}\"/>"));
        self.restyle(id, from.at + 1..to.at + 1, |r| r.props.with("rStyle", look.as_deref()))?;
        Ok(pos(to.at + 2))
    }

    /// The element of a link, with what the one there says besides.
    fn link_el(&mut self, near: NodeId, was: Option<El>, lead: &LinkTo) -> Result<El> {
        let mut e = was.unwrap_or_else(|| El::new("w:hyperlink"));
        for attr in ["r:id", "w:anchor", "w:docLocation"] {
            e.unset(attr);
        }
        match lead {
            LinkTo::Address(a) => e.set("r:id", self.add_link(near, a)?),
            LinkTo::Bookmark(b) => e.set("w:anchor", b),
        }
        e.set("w:history", "1");
        Ok(e)
    }

    /// Lets a link lead elsewhere.
    fn lead_to(&mut self, id: NodeId, h: &Held, lead: &LinkTo, moved: &mut Vec<Moved>) -> Result<()> {
        if let Some(f) = &h.field {
            let mut code = f.parts();
            code.args.clear();
            code.set('l', None);
            match lead {
                LinkTo::Address(a) => code.args.push(a.clone()),
                LinkTo::Bookmark(b) => code.set('l', Some(b)),
            }
            return self.set_code(id, f, &code.to_string(), moved);
        }
        let at = Pos { para: id, at: h.outer.start };
        let was = self.para(id)?.run_at(at.at).and_then(|r| r.obj.as_ref()?.el());
        let open = self.link_el(id, was, lead)?.to_string();
        self.replace_object(at, &format!("{}>", open.trim_end_matches("/>")))
    }

    /// Takes a link off what is selected or at the caret. Its words stay.
    pub fn remove_link(&mut self, s: Selection, moved: &mut Vec<Moved>) -> Result<()> {
        let snap = self.snapshot().clone();
        let Some((from, to)) = snap.ordered(s) else { return Ok(()) };
        let Some(story) = snap.stories.iter().find(|s| s.para(from.para).is_some()) else { return Ok(()) };
        for p in story.paras().into_iter().skip_while(|p| p.id != from.para) {
            let start = if p.id == from.para { from.at } else { 0 };
            let end = if p.id == to.para { to.at } else { p.len() };
            let inside = |h: &Held| h.outer.start <= end && start < h.outer.end;
            for h in held(&snap, &story.part, p).iter().rev().filter(|h| inside(h)) {
                self.unlink(p.id, h, moved)?;
            }
            if p.id == to.para {
                break;
            }
        }
        Ok(())
    }

    fn unlink(&mut self, id: NodeId, h: &Held, moved: &mut Vec<Moved>) -> Result<()> {
        let snap = self.snapshot().clone();
        let formats = Formats::new(&snap);
        let of_links = |style: &str| {
            ["Hyperlink", "FollowedHyperlink"].iter().any(|n| formats.named(n).is_some_and(|s| &*s.id == style))
        };
        self.restyle(id, h.link.range.clone(), |r| {
            let own = r.props.el("rStyle").is_some_and(|e| e.val().is_some_and(of_links));
            if own { r.props.with("rStyle", None) } else { r.props.clone() }
        })?;
        for gone in [h.link.range.end..h.outer.end, h.outer.start..h.link.range.start] {
            for at in gone.clone().rev() {
                self.take_object(Pos { para: id, at })?;
            }
            moved.push(Moved::Text { at: Pos { para: id, at: gone.start }, old: gone.len(), new: 0 });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_completed() {
        for (typed, meant) in [
            ("https://a.org/b c", "https://a.org/b c"),
            (" www.example.org ", "https://www.example.org"),
            ("example.org/a:b", "https://example.org/a:b"),
            ("example.org:8080/a", "https://example.org:8080/a"),
            ("me@example.org", "mailto:me@example.org"),
            ("mailto:me@example.org", "mailto:me@example.org"),
            ("notes.docx", "notes.docx"),
            ("../notes.docx", "../notes.docx"),
            ("C:\\notes.docx", "C:\\notes.docx"),
            ("some words", "some words"),
        ] {
            assert_eq!(full(typed), meant);
        }
    }
}
