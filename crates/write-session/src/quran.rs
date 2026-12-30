//! Verses of the Qur'an in a document.
use crate::{
    Error, Sample, Session,
    sample::para_of,
    sections::{put_on, styled},
};
use std::sync::Arc;
use write_doc::{
    CharChange, Editor, ParaChange, Pos, Setting,
    format::{Align, LineHeight},
    model::{Para, Props},
};
use write_quran::Passage;

/// The fonts that come with Write and have every sign of the text, the one of the mushaf of Madina first.
pub const KHATS: [&str; 6] =
    ["DigitalKhatt New Madina", "Amiri Quran", "Scheherazade New", "Amiri", "Noto Naskh Arabic", "Noto Sans Arabic"];

/// How a quote says where it is from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reference {
    None,
    /// `(QS. Al-Baqarah [2]: 255)`
    #[default]
    Latin,
    /// `[البقرة: ٢٥٥]`
    Arabic,
}

/// Verses, and how they are to stand in a text.
#[derive(Clone, Debug, PartialEq)]
pub struct Quote {
    pub passage: Passage,
    /// The font, by name.
    pub khat: Arc<str>,
    /// In points.
    pub size: f32,
    /// In a paragraph of their own, and not in the sentence.
    pub apart: bool,
    /// The brackets that only verses have.
    pub brackets: bool,
    /// The sign after each verse with its number.
    pub numbers: bool,
    /// The line that stands above the surah, if the first verse is the first of one.
    pub bismillah: bool,
    pub reference: Reference,
}

impl Quote {
    pub fn new(passage: Passage) -> Quote {
        Quote {
            passage,
            khat: KHATS[0].into(),
            size: 18.0,
            apart: true,
            brackets: true,
            numbers: true,
            bismillah: false,
            reference: Reference::default(),
        }
    }

    fn above(&self) -> Option<&'static str> {
        write_quran::bismillah(self.passage.surah).filter(|_| self.bismillah && self.passage.from == 1)
    }

    /// The verses as they are read, with what stands around them.
    fn verses(&self) -> String {
        // The number stays on the line of the end of its verse.
        let number = |n| if self.numbers { format!("\u{A0}\u{6DD}{}", write_quran::digits(n)) } else { String::new() };
        let verses: Vec<String> = self.passage.verses().map(|(n, text)| format!("{text}{}", number(n))).collect();
        let verses = verses.join(" ");
        if self.brackets { format!("\u{FD3F}{verses}\u{FD3E}") } else { verses }
    }

    /// Where they are from, and the letters for that, made from those of the text around.
    fn source(&self, near: &Props, look: &Look) -> Option<(String, Props)> {
        match self.reference {
            Reference::None => None,
            Reference::Latin => {
                let letters = look.letters(near, &[CharChange::FromRight(false)]);
                Some((format!("({})", self.passage.reference()), letters))
            }
            Reference::Arabic => {
                let change = [CharChange::FromRight(true), CharChange::Language("ar-SA".into())];
                Some((format!("[{}]", self.passage.reference_in_arabic()), look.letters(near, &change)))
            }
        }
    }

    fn letters(&self, look: &Look) -> Props {
        // The fonts have no bold and no slanted letters.
        let changes = [
            CharChange::FromRight(true),
            CharChange::Font(self.khat.clone()),
            CharChange::Size(self.size),
            CharChange::Bold(false),
            CharChange::Italic(false),
            CharChange::Language("ar-SA".into()),
            CharChange::Unchecked(true),
        ];
        look.letters(&Props::default(), &changes)
    }

    /// The paragraphs that verses stand in by themselves, made from the one around. If that is an item of a list, its
    /// number is that of the first of them where they are `numbered`.
    fn paras(&self, own: &Props, numbered: bool, look: &Look) -> Vec<(Props, (String, Props))> {
        let letters = self.letters(look);
        let mark = write_doc::mark_props(&letters);
        let mut out = Vec::new();
        for (text, middle) in [(self.above().map(String::from), true), (Some(self.verses()), false)] {
            let Some(text) = text else { continue };
            let item = numbered && out.is_empty();
            let now = if item { own.clone() } else { look.without_number(own) };
            // What one says about the lines of a text could cut off the signs above and below these letters.
            let now = look.para(&now, &[ParaChange::FromRight(true), ParaChange::Line(LineHeight::Multiple(1.0))]);
            let align = match look.by.formats.para(&now, look.by.cell).align {
                _ if middle => Some(Align::Center),
                Align::Left => Some(Align::Right),
                _ => None,
            };
            let first = (!item).then_some(ParaChange::First(0.0));
            let below = (middle || self.reference != Reference::None).then_some(ParaChange::KeepNext(true));
            let more: Vec<_> = align.map(ParaChange::Align).into_iter().chain(first).chain(below).collect();
            out.push((look.para(&now, &more).with("rPr", mark.as_deref()), (text, letters.clone())));
        }
        out
    }
}

/// Makes looks for a paragraph with a style, in a cell or not.
struct Look<'a> {
    style: Arc<str>,
    by: Setting<'a>,
}

impl Look<'_> {
    fn letters(&self, from: &Props, changes: &[CharChange]) -> Props {
        changes.iter().fold(from.clone(), |p, c| self.by.formats.change_run(&self.style, self.by.cell, &p, c))
    }

    fn para(&self, from: &Props, changes: &[ParaChange]) -> Props {
        changes.iter().fold(from.clone(), |p, c| self.by.formats.change_para(&self.style, self.by.cell, &p, c))
    }

    /// The paragraph below an item of a list, which begins where the text of the item does.
    fn without_number(&self, own: &Props) -> Props {
        let format = self.by.formats.para(own, self.by.cell);
        match format.list {
            Some(_) => {
                let changes = [ParaChange::List(None), ParaChange::Left(format.left), ParaChange::First(0.0)];
                self.para(own, &changes)
            }
            None => own.clone(),
        }
    }
}

/// Whether a space is wanted between verses and what stands beside them. These signs stand close to them.
fn wants_space(beside: Option<char>, close: &[char]) -> bool {
    beside.is_some_and(|c| !c.is_whitespace() && !close.contains(&c))
}

/// Whether there is no text in a part of a paragraph.
fn blank(p: &Para, from: usize, to: usize) -> bool {
    p.plain_in(from..to).is_empty()
}

impl Session {
    /// Puts verses in the place of the selection. The caret goes to the end of them, where the text goes on as it did.
    pub fn insert_quote(&mut self, q: &Quote) -> Result<(), Error> {
        self.let_go();
        self.spare_mark();
        let (near, pen) = (self.first_letters(), self.pen());
        if !q.apart {
            self.change(|e, at| q.put_in_line(e, at, &near, pen.setting()))?;
            // Without a reference, what is typed next would look like the verse.
            self.pending = Some(near);
            return Ok(());
        }
        let from = self.snapshot().ordered(self.selection()).map_or(self.selection().head, |(a, _)| a);
        let next = self.next_style(from.para);
        self.change(|e, at| q.put_apart(e, at, &near, next.as_deref(), pen.setting()))
    }

    /// Verses as they would stand in the text, in lines of at most this width.
    pub fn quote_sample(&mut self, q: &Quote, width: f32) -> Sample {
        let formats = self.layout().formats.clone();
        let own = Props::default();
        let look = Look { style: formats.style_of(&own), by: Setting { formats: &formats, cell: None } };
        let source = q.source(&Props::default(), &look);
        let paras = if q.apart {
            let paras = q.paras(&own, false, &look).into_iter().map(|(props, piece)| para_of(props, &[piece]));
            paras.chain(source.map(|s| para_of(own.clone(), &[s]))).collect()
        } else {
            let letters = q.letters(&look);
            let line = q.above().map(|line| (format!("{line} "), letters.clone()));
            let source = source.map(|(text, letters)| (format!(" {text}"), letters));
            let pieces: Vec<_> = line.into_iter().chain([(q.verses(), letters)]).chain(source).collect();
            vec![para_of(own, &pieces)]
        };
        self.sample_of(paras, width)
    }
}

impl Quote {
    fn put_in_line(&self, e: &mut Editor, at: Pos, near: &Props, by: Setting) -> write_doc::Result<Pos> {
        let p = e.para(at.para)?;
        let look = Look { style: by.formats.style_of(&p.props), by };
        let text: Vec<char> = p.text.chars().collect();
        let before = at.at.checked_sub(1).and_then(|i| text.get(i).copied());
        let mut at = at;
        if wants_space(before, &['(', '[', '{', '«', '“', '"']) {
            at = e.insert_text(at, " ", Some(near))?;
        }
        let above = self.above().map(|line| format!("{line} ")).unwrap_or_default();
        let after = text.get(at.at).copied();
        at = e.insert_text(at, &format!("{above}{}", self.verses()), Some(&self.letters(&look)))?;
        if let Some((source, letters)) = self.source(near, &look) {
            at = e.insert_text(at, &format!(" {source}"), Some(&letters))?;
        }
        if wants_space(after, &[')', ']', '}', '»', '”', '"', '.', ',', ';', ':', '!', '?', '…']) {
            at = e.insert_text(at, " ", Some(near))?;
        }
        Ok(at)
    }

    /// `next` is the style that follows that of the paragraph, where that is another.
    fn put_apart(
        &self,
        e: &mut Editor,
        mut at: Pos,
        near: &Props,
        next: Option<&str>,
        by: Setting,
    ) -> write_doc::Result<Pos> {
        let p = e.para(at.para)?;
        let (begun, rest) = (!blank(&p, 0, at.at), !blank(&p, at.at, p.len()));
        let mut near = near.clone();
        if begun {
            at = e.split(at)?;
            if let Some(next) = next.filter(|_| !rest) {
                put_on(e, at, Some(styled(next)))?;
                near = Props::default();
            }
        }
        let own = e.para(at.para)?.props.with("sectPr", None);
        let look = Look { style: by.formats.style_of(&own), by };
        for (props, (text, letters)) in self.paras(&own, !begun, &look) {
            let id = at.para;
            at = e.insert_text(at, &text, Some(&letters))?;
            at = e.split(at)?;
            e.set_props(id, &props)?;
        }
        // Below it goes on as it was, where a section can end.
        let below = |e: &mut Editor, at: Pos| {
            let end = e.para(at.para)?.props.get("sectPr").map(str::to_string);
            e.set_props(at.para, &look.without_number(&own).with("sectPr", end.as_deref()))
        };
        below(e, at)?;
        if let Some((source, letters)) = self.source(&near, &look) {
            at = e.insert_text(at, &source, Some(&letters))?;
            if rest {
                let after = e.split(at)?;
                below(e, after)?;
            }
        }
        Ok(at)
    }
}
