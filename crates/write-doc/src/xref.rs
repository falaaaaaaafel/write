//! Cross-references: text that tells where something else is or what it says, and keeps up with that.
use crate::{
    Editor, Moved, NoteKind, NoteRef, Pos, Result, Snapshot,
    caption::{counts, text_after},
    code::Code,
    field::field_items,
    format::Formats,
    marks::{Free, marks_of},
    model::{Group, Para, Props},
    noting,
    refs::{Pages, Way},
    toc::apart,
};
use std::{collections::HashMap, ops::Range, sync::Arc};

/// The kinds of things that a reference can lead to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetKind {
    /// Paragraphs in lists with numbers, and headings that have one.
    Numbered,
    Heading,
    Bookmark,
    /// The captions with a label.
    Caption(String),
    Note(NoteKind),
}

/// What a reference says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// The whole text.
    Text,
    LabelAndNumber,
    /// What comes after the number of a caption.
    CaptionText,
    Page,
    /// The number of the paragraph.
    Number(Way),
    /// Whether it is above or below.
    Beside,
    /// The number of a note or its own mark, as text or raised like that.
    Mark {
        raised: bool,
    },
}

impl TargetKind {
    /// What a reference to something of this kind can say. The most usual comes first.
    pub fn shows(&self) -> &'static [Show] {
        use Show::*;
        const NEAR: Show = Number(Way::Near);
        const OWN: Show = Number(Way::Own);
        const WHOLE: Show = Number(Way::Whole);
        match self {
            TargetKind::Numbered => &[NEAR, OWN, WHOLE, Text, Page, Beside],
            TargetKind::Heading | TargetKind::Bookmark => &[Text, Page, NEAR, OWN, WHOLE, Beside],
            TargetKind::Caption(_) => &[Text, LabelAndNumber, CaptionText, Page, Beside],
            TargetKind::Note(_) => &[Mark { raised: false }, Mark { raised: true }, Page, Beside],
        }
    }
}

/// How a new reference is to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub show: Show,
    /// Leads there when it is clicked.
    pub link: bool,
    /// Tells also whether that is above or below. Only for numbers and pages.
    pub beside: bool,
    /// What stands between the numbers of two paragraphs.
    pub between: String,
}

impl Default for Reference {
    fn default() -> Self {
        Reference { show: Show::Text, link: true, beside: false, between: String::new() }
    }
}

/// Something in the text that a reference can lead to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub kind: TargetKind,
    /// What it is called in a list.
    pub text: String,
    /// How far it is below others in such a list.
    pub level: usize,
    pub(crate) range: Range<Pos>,
    /// The bookmark that it is.
    name: Option<String>,
    /// Where the number of a caption ends, and where its text begins if it has any.
    number: Option<(Pos, Option<Pos>)>,
}

impl Target {
    pub fn at(&self) -> Pos {
        self.range.start
    }

    /// The part that a reference is about.
    fn part(&self, show: Show) -> Option<Range<Pos>> {
        let Range { start, end } = self.range;
        match (show, self.number) {
            (Show::LabelAndNumber, Some((number, _))) => Some(start..number),
            (Show::CaptionText, Some((_, text))) => Some(text?..end),
            _ => Some(start..end),
        }
    }

    /// Whether there is something that a reference could say.
    pub fn tells(&self, show: Show) -> bool {
        self.part(show).is_some()
    }
}

/// The caption that a paragraph is, if it has this label.
fn caption(p: &Para, label: &str) -> Option<Target> {
    let fields = p.fields();
    let f = fields.iter().find(|f| counts(&f.parts(), label) && !f.parts().has('h'))?;
    let text = text_after(p, f.range.end);
    let pos = |at: usize| Pos { para: p.id, at };
    Some(Target {
        kind: TargetKind::Caption(label.into()),
        text: p.plain().trim().into(),
        level: 0,
        range: pos(0)..pos(p.len()),
        name: None,
        number: Some((pos(f.range.end), text.map(pos))),
    })
}

impl Snapshot {
    /// What there is of a kind in the text, as it comes. Bookmarks can also be in headers and notes.
    pub fn targets(&self, formats: &Formats, kind: &TargetKind, pages: Pages) -> Vec<Target> {
        let paras = self.body().paras();
        match kind {
            TargetKind::Bookmark => {
                let named = self.bookmarks().into_iter().filter(|b| !b.name.starts_with('_'));
                named
                    .map(|b| Target {
                        kind: TargetKind::Bookmark,
                        text: b.name.clone(),
                        level: 0,
                        range: b.range,
                        name: Some(b.name),
                        number: None,
                    })
                    .collect()
            }
            TargetKind::Caption(label) => {
                paras.into_iter().filter(|p| p.has_fields()).filter_map(|p| caption(p, label)).collect()
            }
            TargetKind::Note(of) => {
                let (numbers, notes) = (self.note_numbers(pages), self.all_notes());
                paras.into_iter().flat_map(|p| notes_told(p, *of, &numbers, &notes)).collect()
            }
            TargetKind::Numbered | TargetKind::Heading => {
                let labels = formats.labels(self.body());
                let listed = |p: &&std::sync::Arc<Para>| {
                    let label = labels.get(&p.id).filter(|l| !l.bullet && !l.text.trim().is_empty());
                    let level = match kind {
                        TargetKind::Numbered => label?.level,
                        _ => formats.para(&p.props, None).outline?,
                    };
                    let text = p.plain();
                    let parts = [label.map_or("", |l| l.text.trim()), text.trim()];
                    let text = parts.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
                    let range = Pos { para: p.id, at: 0 }..Pos { para: p.id, at: p.len() };
                    let kind = kind.clone();
                    (!text.is_empty()).then_some(Target { kind, text, level, range, name: None, number: None })
                };
                paras.iter().filter_map(listed).collect()
            }
        }
    }

    /// The text between two places, with a blank between paragraphs.
    pub fn text_between(&self, range: &Range<Pos>) -> String {
        let paras: Vec<_> = self.stories.iter().flat_map(|s| s.paras()).collect();
        let place = |pos: Pos| paras.iter().position(|p| p.id == pos.para);
        let (Some(a), Some(z)) = (place(range.start), place(range.end)) else { return String::new() };
        let part = |n: usize| {
            let from = if n == a { range.start.at } else { 0 };
            paras[n].plain_in(from..if n == z { range.end.at } else { usize::MAX })
        };
        (a..=z).map(part).collect::<Vec<_>>().join(" ")
    }

    /// A bookmark that Word or Write made for references to exactly this text.
    fn reference_mark(&self, range: &Range<Pos>) -> Option<String> {
        let p = self.stories.iter().find_map(|s| s.para(range.start.para))?;
        let same = |r: &Range<Pos>| {
            let seen = |r: &Range<Pos>| {
                let r = r.start.at..r.end.at;
                let marks = p.note_marks().into_iter().filter(|m| r.start <= m.start && m.end <= r.end);
                (p.seen_in(r.clone()), marks.map(|m| m.start).collect::<Vec<_>>())
            };
            let nothing = |r: &Range<Pos>| seen(r).0.is_empty() && seen(r).1.is_empty();
            (r.start.para, r.end.para) == (p.id, p.id) && !nothing(r) && seen(r) == seen(range)
        };
        self.bookmarks().into_iter().find(|b| b.name.starts_with("_Ref") && same(&b.range)).map(|b| b.name)
    }
}

/// The notes of a kind that a paragraph refers to, by their marks and what they say.
fn notes_told(
    p: &Para,
    of: NoteKind,
    numbers: &HashMap<NoteRef, String>,
    notes: &HashMap<NoteRef, &Arc<Group>>,
) -> Vec<Target> {
    let marks = p.note_marks();
    let told = |(at, note, own): (usize, NoteRef, bool)| {
        let mark = marks.iter().find(|m| m.start == at)?.clone();
        let shown = match own {
            true => p.plain_in(mark.clone()),
            false => numbers.get(&note).cloned().unwrap_or_default(),
        };
        let says = noting::says(notes.get(&note)?);
        // An own mark is a part of what the note says.
        let text = if own && says.starts_with(&shown) { says } else { format!("{shown} {says}").trim().into() };
        let pos = |at| Pos { para: p.id, at };
        Some(Target {
            kind: TargetKind::Note(of),
            text,
            level: 0,
            range: pos(mark.start)..pos(mark.end),
            name: None,
            number: None,
        })
    };
    NoteRef::all_in(p).filter(|n| n.1.kind == of).filter_map(told).collect()
}

impl Reference {
    fn code(&self, name: &str) -> Code {
        let mut code = Code::read(match self.show {
            Show::Page => "PAGEREF",
            Show::Mark { .. } => "NOTEREF",
            _ => "REF",
        });
        code.args.push(name.into());
        if let Show::Number(way) = self.show {
            let switch = match way {
                Way::Own => 'n',
                Way::Near => 'r',
                Way::Whole => 'w',
            };
            code.set(switch, Some(""));
            code.set('d', Some(&*self.between).filter(|b| !b.is_empty()));
        }
        if self.show == Show::Beside || self.beside && matches!(self.show, Show::Page | Show::Number(_)) {
            code.set('p', Some(""));
        }
        if self.show == (Show::Mark { raised: true }) {
            code.set('f', Some(""));
        }
        code.set('h', self.link.then_some(""));
        code
    }
}

impl Editor<'_> {
    /// Puts a reference to something at a place, with this look or that of the text there. `moved` tells what this
    /// edit changed before. Returns the place after it.
    pub fn insert_reference(
        &mut self,
        at: Pos,
        to: &Target,
        how: &Reference,
        look: Option<&Props>,
        moved: &mut Vec<Moved>,
    ) -> Result<Pos> {
        let Some(part) = to.part(how.show) else {
            return Err(crate::Error::Edit("there is nothing that the reference could say".into()));
        };
        let before = moved.len();
        let name = self.name_target(to, &part, moved)?;
        let at = Moved::through(&moved[before..], at);
        // This stands there until the fields are brought up to date, and after that only where Write cannot tell.
        let text = match how.show {
            Show::Page | Show::Mark { .. } => "1".into(),
            Show::Number(_) => "0".into(),
            Show::Beside => "above".into(),
            _ => self.snapshot().text_between(&part),
        };
        let look = look.map_or_else(|| self.typing_props(at), |l| Ok(l.clone()))?;
        let mut items = field_items(&how.code(&name).to_string(), &text, &look, &look);
        // The slant of a name and the like comes with it.
        let snap = self.snapshot().clone();
        let whole = matches!(how.show, Show::Text | Show::LabelAndNumber | Show::CaptionText);
        if let Some(p) = snap.para(part.start.para).filter(|_| whole && part.start.para == part.end.para) {
            let apart = apart(&Formats::new(&snap), p);
            let letters = items.iter_mut().filter(|i| i.obj.is_none());
            for (item, (at, _)) in letters.zip(p.seen_in(part.start.at..part.end.at)) {
                let own = p.run_at(at).map(|r| apart(&r.props)).unwrap_or_default();
                item.props = own.iter().fold(look.clone(), |l, (k, v)| l.with(k, Some(v)));
            }
        }
        self.insert_items(at, &items)
    }

    /// The name of the bookmark for a part of something, which it gets if there is none yet.
    pub(crate) fn name_target(&mut self, to: &Target, part: &Range<Pos>, moved: &mut Vec<Moved>) -> Result<String> {
        let snap = self.snapshot().clone();
        if let Some(name) = to.name.clone().or_else(|| snap.reference_mark(part)) {
            return Ok(name);
        }
        let (name, id) = Free::new(&snap, "_Ref").take();
        let (start, end) = marks_of(&name, id);
        self.put_around(part, &start, &end, moved)?;
        Ok(name)
    }
}
