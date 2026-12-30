//! Verses of the Qur'an in a document.
use crate::{
    Error, Sample, Session,
    look::shows,
    sample::para_of,
    sections::{put_on, styled},
};
use std::{
    collections::HashSet,
    ops::Range,
    sync::{Arc, LazyLock},
};
use write_doc::{
    CharChange, Editor, ParaChange, Pos, SIZE_RANGE, Setting,
    format::{Align, LineHeight},
    model::{Para, Props, Run},
};
use write_quran::Passage;

/// The fonts that come with Write and have every sign of the text, the one of the mushaf of Madina first.
pub const VERSE_FONTS: [&str; 6] =
    ["DigitalKhatt New Madina", "Amiri Quran", "Scheherazade New", "Amiri", "Noto Naskh Arabic", "Noto Sans Arabic"];

/// Whether a font was made for the text, going by its name.
pub fn made_for_verses(font: &str) -> bool {
    let small = font.to_lowercase();
    ["quran", "qur'an", "kfgqpc", "uthman", "hafs", "mushaf", "lpmq"].iter().any(|part| small.contains(part))
}

/// Whether a word is the name of a surah as references have it, or that without what stands before its hyphen.
pub(crate) fn is_surah_name(word: &str) -> bool {
    static NAMES: LazyLock<HashSet<String>> = LazyLock::new(|| {
        let words = write_quran::surahs().iter().flat_map(|s| write_spell::words(s.name)).map(|w| w.text);
        words.flat_map(|w| [w.rsplit('-').next().unwrap_or_default().to_string(), w]).collect()
    });
    NAMES.contains(word)
}

/// A sample has verses up to so many letters, unless the first one has more.
const SHOWN: usize = 600;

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

/// How verses are to stand in a text.
#[derive(Clone, Debug, PartialEq)]
pub struct Quoting {
    /// The font, by name.
    pub font: Arc<str>,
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

impl Default for Quoting {
    fn default() -> Self {
        Quoting {
            font: VERSE_FONTS[0].into(),
            size: 18.0,
            apart: true,
            brackets: true,
            numbers: true,
            bismillah: false,
            reference: Reference::default(),
        }
    }
}

impl Quoting {
    /// What [`Quoting::write`] wrote.
    pub(crate) fn read(line: &str) -> Option<Quoting> {
        let mut parts = line.splitn(3, ' ');
        let (what, size, font) = (parts.next()?, parts.next()?.parse().ok()?, parts.next()?);
        let has = |word| what.split(',').any(|w| w == word);
        let reference = match () {
            _ if has("latin") => Reference::Latin,
            _ if has("arabic") => Reference::Arabic,
            _ => Reference::None,
        };
        let sound = SIZE_RANGE.0 <= size && size <= SIZE_RANGE.1 && !font.trim().is_empty();
        sound.then(|| Quoting {
            font: font.into(),
            size,
            apart: has("apart"),
            brackets: has("brackets"),
            numbers: has("numbers"),
            bismillah: has("bismillah"),
            reference,
        })
    }

    /// All of it in one line, to keep for the next time.
    pub(crate) fn write(&self) -> String {
        let what = [
            (self.apart, "apart"),
            (self.brackets, "brackets"),
            (self.numbers, "numbers"),
            (self.bismillah, "bismillah"),
            (self.reference == Reference::Latin, "latin"),
            (self.reference == Reference::Arabic, "arabic"),
        ];
        let what: Vec<_> = what.iter().filter(|w| w.0).map(|w| w.1).collect();
        // Something has to stand there also when all is off.
        let what = if what.is_empty() { "bare".into() } else { what.join(",") };
        format!("{what} {} {}", self.size, self.font)
    }
}

/// Verses to put in a text.
#[derive(Clone, Debug, PartialEq)]
pub struct Quote {
    pub passage: Passage,
    pub how: Quoting,
}

impl Quote {
    fn above(&self) -> Option<&'static str> {
        write_quran::bismillah(self.passage.surah).filter(|_| self.how.bismillah && self.passage.from == 1)
    }

    /// The verses as they are read up to one of them, with what stands around them.
    fn verses_to(&self, last: u16) -> String {
        // The number stays on the line of the end of its verse.
        let number =
            |n| if self.how.numbers { format!("\u{A0}\u{6DD}{}", write_quran::digits(n)) } else { String::new() };
        let verses = Passage { to: last, ..self.passage }.verses();
        let mut verses: Vec<String> = verses.map(|(n, text)| format!("{text}{}", number(n))).collect();
        if last < self.passage.to {
            verses.push("…".into());
        }
        let verses = verses.join(" ");
        if self.how.brackets { format!("\u{FD3F}{verses}\u{FD3E}") } else { verses }
    }

    /// Where they are from, and the letters for that, made from those of the text around.
    fn source(&self, near: &Props, look: &Look) -> Option<(String, Props)> {
        match self.how.reference {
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
            CharChange::Font(self.how.font.clone()),
            CharChange::Size(self.how.size),
            CharChange::Bold(false),
            CharChange::Italic(false),
            CharChange::Language("ar-SA".into()),
            CharChange::Unchecked(true),
        ];
        look.letters(&Props::default(), &changes)
    }

    /// The paragraphs that verses stand in by themselves, made from the one around. If that is an item of a list, its
    /// number is that of the first of them where they are `numbered`.
    fn paras(&self, own: &Props, numbered: bool, verses: String, look: &Look) -> Vec<(Props, (String, Props))> {
        let letters = self.letters(look);
        let mark = write_doc::mark_props(&letters);
        let mut out = Vec::new();
        for (text, middle) in [(self.above().map(String::from), true), (Some(verses), false)] {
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
            let below = (middle || self.how.reference != Reference::None).then_some(ParaChange::KeepNext(true));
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

/// Whether nothing that is seen stands in a part of a paragraph, neither text nor a picture.
fn blank(p: &Para, part: Range<usize>) -> bool {
    let seen = |(at, r): (usize, &Run)| r.obj.is_some() && shows(r) && part.contains(&at);
    p.plain_in(part.clone()).is_empty() && !p.spans().any(seen)
}

impl Session {
    /// Puts verses in the place of the selection. The caret goes to the end of them, where the text goes on as it did.
    pub fn insert_quote(&mut self, q: &Quote) -> Result<(), Error> {
        self.let_go();
        self.spare_mark();
        let (mut near, pen) = (self.first_letters(), self.pen());
        if q.how.apart {
            let from = self.snapshot().ordered(self.selection()).map_or(self.selection().head, |(a, _)| a);
            let next = self.next_style(from.para);
            self.change(|e, at| q.put_apart(e, at, &mut near, next.as_deref(), pen.setting()))?;
        } else {
            self.change(|e, at| q.put_in_line(e, at, &near, pen.setting()))?;
        }
        // What is typed next is neither a verse nor a reference.
        self.pending = Some(near);
        Ok(())
    }

    /// The fonts to write verses in: those that come with Write, and what else is on this computer that was made for it.
    pub fn verse_fonts(&self) -> Vec<String> {
        let made = |name: &String| made_for_verses(name) && !VERSE_FONTS.contains(&name.as_str());
        let others = self.fonts().families().into_iter().filter(made);
        VERSE_FONTS.iter().map(|k| k.to_string()).chain(others).collect()
    }

    /// Verses as they would stand in the text, in lines of at most this width. Of many, only the first are there.
    pub fn quote_sample(&mut self, q: &Quote, width: f32) -> Sample {
        let mut letters = 0;
        let fits = |(_, text): &(u16, &str)| {
            letters += text.chars().count();
            letters <= SHOWN
        };
        let verses = q.verses_to(q.passage.verses().take_while(fits).last().map_or(q.passage.from, |v| v.0));
        let formats = self.layout().formats.clone();
        let own = Props::default();
        let look = Look { style: formats.style_of(&own), by: Setting { formats: &formats, cell: None } };
        let paras = if q.how.apart {
            let source = q.source(&own, &look);
            let paras = q.paras(&own, false, verses, &look).into_iter().map(|(props, piece)| para_of(props, &[piece]));
            paras.chain(source.map(|s| para_of(own.clone(), &[s]))).collect()
        } else {
            let pieces = q.pieces(&own, &verses, &look);
            vec![para_of(own, &pieces)]
        };
        self.sample_of(paras, width)
    }
}

impl Quote {
    /// What goes in a sentence, with its letters.
    fn pieces(&self, near: &Props, verses: &str, look: &Look) -> Vec<(String, Props)> {
        let above = self.above().map(|line| format!("{line} ")).unwrap_or_default();
        let source = self.source(near, look).map(|(text, letters)| (format!(" {text}"), letters));
        [(format!("{above}{verses}"), self.letters(look))].into_iter().chain(source).collect()
    }

    fn put_in_line(&self, e: &mut Editor, mut at: Pos, near: &Props, by: Setting) -> write_doc::Result<Pos> {
        let p = e.para(at.para)?;
        let look = Look { style: by.formats.style_of(&p.props), by };
        let text: Vec<char> = p.text.chars().collect();
        let (before, after) = (at.at.checked_sub(1).and_then(|i| text.get(i).copied()), text.get(at.at).copied());
        if wants_space(before, &['(', '[', '{', '«', '“', '"']) {
            at = e.insert_text(at, " ", Some(near))?;
        }
        for (text, letters) in self.pieces(near, &self.verses_to(self.passage.to), &look) {
            at = e.insert_text(at, &text, Some(&letters))?;
        }
        if wants_space(after, &[')', ']', '}', '»', '”', '’', '"', '.', ',', ';', ':', '!', '?', '…', '،', '؛', '؟'])
        {
            at = e.insert_text(at, " ", Some(near))?;
        }
        Ok(at)
    }

    /// `next` is the style that follows that of the paragraph, where that is another, as after a heading. `near` becomes
    /// the look of the text below then.
    fn put_apart(
        &self,
        e: &mut Editor,
        mut at: Pos,
        near: &mut Props,
        next: Option<&str>,
        by: Setting,
    ) -> write_doc::Result<Pos> {
        let p = e.para(at.para)?;
        let (begun, rest) = (!blank(&p, 0..at.at), !blank(&p, at.at..p.len()));
        if begun {
            at = e.split(at)?;
        }
        let was = e.para(at.para)?.props.with("sectPr", None);
        let look = |own: &Props| Look { style: by.formats.style_of(own), by };
        // Only the first of all of it begins on a new page.
        let plain = |own: &Props| look(own).para(own, &[ParaChange::PageBreakBefore(false)]);
        let own = match next {
            Some(next) => {
                *near = Props::default();
                styled(next)
            }
            None => was.clone(),
        };
        let breaks = !begun && by.formats.para(&was, by.cell).page_break_before;
        for (i, (props, (text, letters))) in
            self.paras(&own, !begun, self.verses_to(self.passage.to), &look(&own)).into_iter().enumerate()
        {
            let id = at.para;
            at = e.insert_text(at, &text, Some(&letters))?;
            at = e.split(at)?;
            let first = breaks && i == 0;
            e.set_props(id, &look(&props).para(&props, &[ParaChange::PageBreakBefore(first)]))?;
        }
        // Below it goes on as it was, where a section can end.
        let below = |own: &Props| Some(plain(&look(own).without_number(own)));
        let source = self.source(near, &look(&own));
        let goes_on = if rest { &was } else { &own };
        at = put_on(e, at, below(if source.is_some() { &own } else { goes_on }))?;
        if let Some((source, letters)) = source {
            at = e.insert_text(at, &source, Some(&letters))?;
            if rest {
                let after = e.split(at)?;
                put_on(e, after, below(goes_on))?;
            }
        }
        Ok(at)
    }
}
