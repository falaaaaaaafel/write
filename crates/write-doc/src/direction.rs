//! Which way the letters of a text run.
//!
//! In a file each run says whether it runs from right to left. Word goes by that for spaces, signs and digits, and takes
//! the font, the size and the weight for such text by it. Without it, Arabic text comes apart in Word.
use crate::{
    Editor, Pos, Result,
    change::{CharChange, ParaChange},
    format::{Align, CellText, Formats},
    model::{NodeId, Para, Props, Run},
};
use std::ops::Range;
use unicode_bidi::{BidiClass, Level, ParagraphBidiInfo, bidi_class};

/// The first part of the name of a language, such as `fa` of `fa-IR`.
fn plain(tag: &str) -> String {
    tag.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase()
}

/// A script that is written from right to left and has letters of its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RtlScript {
    Hebrew,
    Arabic,
    Syriac,
    Thaana,
}

impl RtlScript {
    /// The script of a letter, or of a mark or sign that is used only with it.
    pub fn of(c: char) -> Option<RtlScript> {
        match c as u32 {
            0x590..=0x5FF | 0xFB1D..=0xFB4F => Some(RtlScript::Hebrew),
            0x600..=0x6FF | 0x750..=0x77F | 0x870..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFC => {
                Some(RtlScript::Arabic)
            }
            0x700..=0x74F | 0x860..=0x86F => Some(RtlScript::Syriac),
            0x780..=0x7BF => Some(RtlScript::Thaana),
            _ => None,
        }
    }

    /// Languages that are written with it, or can be. The first stands for it when nothing better is known.
    fn languages(self) -> &'static [&'static str] {
        match self {
            RtlScript::Hebrew => &["he-IL", "iw", "yi"],
            RtlScript::Arabic => &[
                "ar-SA", "fa", "ur", "ps", "sd", "ug", "ku", "ckb", "ks", "pnb", "pa", "prs", "bal", "brh", "glk",
                "lrc", "mzn", "skr", "bqi", "az", "uz", "ms", "jv", "ha",
            ],
            RtlScript::Syriac => &["syr-SY", "arc", "aii"],
            RtlScript::Thaana => &["dv-MV"],
        }
    }

    fn writes(self, language: &str) -> bool {
        self.languages().iter().any(|l| plain(l) == plain(language))
    }

    /// The language to set for text in it, unless the one that it is in will do.
    fn other_language(self, now: Option<&str>) -> Option<&'static str> {
        (!now.is_some_and(|l| self.writes(l))).then_some(self.languages()[0])
    }
}

/// What a theme calls the letters of a language for complex text (RL-11). Without a language they are Arabic.
pub(crate) fn theme_script(language: &str) -> &'static str {
    match plain(language).as_str() {
        "ug" => "Uigh",
        // It is written with Arabic letters in Pakistan only.
        "pa" if !language.ends_with("PK") => "Guru",
        "th" => "Thai",
        "lo" => "Laoo",
        "km" => "Khmr",
        "hi" | "mr" | "ne" | "sa" | "kok" => "Deva",
        "bn" | "as" => "Beng",
        "gu" => "Gujr",
        "ta" => "Taml",
        "te" => "Telu",
        "kn" => "Knda",
        "ml" => "Mlym",
        "or" => "Orya",
        "si" => "Sinh",
        "bo" => "Tibt",
        "am" | "ti" => "Ethi",
        _ if RtlScript::Hebrew.writes(language) => "Hebr",
        _ if RtlScript::Syriac.writes(language) => "Syrc",
        _ if RtlScript::Thaana.writes(language) => "Thaa",
        _ => "Arab",
    }
}

/// Whether a letter runs from right to left. `None` for signs, digits and marks, which go along with letters. Signs that
/// only these scripts have, such as an Arabic comma, are like their letters.
pub fn from_right(c: char) -> Option<bool> {
    match bidi_class(c) {
        BidiClass::L => Some(false),
        BidiClass::R | BidiClass::AL => Some(true),
        BidiClass::ON | BidiClass::CS if RtlScript::of(c).is_some() => Some(true),
        _ => None,
    }
}

/// Whether it is a sign above or below a letter of these scripts, such as those for vowels.
pub fn is_vowel_sign(c: char) -> bool {
    RtlScript::of(c).is_some() && bidi_class(c) == BidiClass::NSM
}

/// How deep each character is in text that runs the other way, in a paragraph that runs from right to left or does
/// not: even from left to right, and odd from right to left.
pub fn depths(text: &[char], bidi: bool) -> Vec<u8> {
    // What ends a line would end the paragraph too.
    let line: String = text.iter().map(|c| if bidi_class(*c) == BidiClass::B { ' ' } else { *c }).collect();
    let info = ParagraphBidiInfo::new(&line, Some(if bidi { Level::rtl() } else { Level::ltr() }));
    line.char_indices().map(|(b, _)| info.levels[b].number()).collect()
}

/// Whether each character runs from right to left, in a paragraph that does so or does not (RL-09).
fn sides(text: &[char], bidi: bool) -> Vec<bool> {
    let has = |way: bool| text.iter().any(|c| from_right(*c) == Some(way));
    // Among nothing but letters that run from left to right, signs need no other font than those.
    if !has(true) && (!bidi || has(false)) {
        return vec![false; text.len()];
    }
    // The last letter so far.
    let mut last = bidi;
    let mut out: Vec<bool> = Vec::with_capacity(text.len());
    for (&c, depth) in text.iter().zip(depths(text, bidi)) {
        let side = match bidi_class(c) {
            BidiClass::EN | BidiClass::AN => last,
            BidiClass::NSM => out.last().copied().unwrap_or(bidi),
            _ => match (from_right(c), depth) {
                (Some(side), _) => side,
                (_, 0) => false,
                (_, 1) => true,
                // In a number, or among words that run against the paragraph.
                _ => last,
            },
        };
        last = from_right(c).unwrap_or(last);
        out.push(side);
    }
    out
}

/// What the look of a paragraph depends on, apart from what it says itself.
#[derive(Clone, Copy)]
pub struct Setting<'a> {
    pub formats: &'a Formats,
    pub cell: Option<&'a CellText>,
}

impl Setting<'_> {
    fn bidi(&self, p: &Para) -> bool {
        self.formats.para(&p.props, self.cell).bidi
    }

    fn marked(&self, p: &Para, r: &Run) -> bool {
        self.formats.run(&self.formats.style_of(&p.props), self.cell, &r.props).rtl
    }

    /// Letters in a paragraph after a change.
    fn change(&self, p: &Para, letters: &Props, change: &CharChange) -> Props {
        self.formats.change_run(&self.formats.style_of(&p.props), self.cell, letters, change)
    }
}

impl Editor<'_> {
    /// Puts text in the place of other text in one paragraph, as [`Editor::replace_text`] does, and says which way it
    /// runs and in which language it is (RL-09). Spaces and signs beside it go along, unless somebody made them run
    /// otherwise. Nothing is said among letters of which the file does not say it either, so that all of a word keeps
    /// its size.
    pub fn write(&mut self, from: Pos, to: usize, text: &str, props: Option<&Props>, by: Setting) -> Result<Pos> {
        let was = self.para(from.para)?;
        let end = self.replace_text(from, to, text, props)?;
        let p = self.para(from.para)?;
        // As much comes after it as before.
        let rest = was.len().saturating_sub(to);
        self.tell_sides(&p, &was.text, from.at..p.len().saturating_sub(rest).max(from.at), by)?;
        Ok(end)
    }

    /// `was` is what the paragraph said before `new` came into it.
    fn tell_sides(&mut self, p: &Para, was: &str, new: Range<usize>, by: Setting) -> Result<()> {
        let has = |text: &str| text.chars().any(|c| from_right(c) == Some(true));
        // Most text has nothing to do with this.
        if !has(was) && !has(&p.text) && !by.bidi(p) && !p.runs.iter().any(|r| by.marked(p, r)) {
            return Ok(());
        }
        let text: Vec<char> = p.text.chars().collect();
        let mut near = (0..new.start).rev().chain(new.end..text.len()).filter_map(|i| Some((i, from_right(text[i])?)));
        if let Some((i, true)) = near.next()
            && let Some((_, r)) = p.spans().find(|(at, r)| (*at..at + r.len).contains(&i))
            && !by.marked(p, r)
        {
            return Ok(());
        }
        let before = sides(&was.chars().collect::<Vec<_>>(), by.bidi(p));
        self.settle_sides(p.id, &before, new.clone(), by)?;
        self.tell_language(p.id, new, by)
    }

    /// Lets what stands around text that was just taken out at a place run as it should now. `was` is what the paragraph
    /// said before.
    pub fn close_sides(&mut self, id: NodeId, was: &str, at: usize, by: Setting) -> Result<()> {
        let before = sides(&was.chars().collect::<Vec<_>>(), by.bidi(&self.para(id)?));
        self.settle_sides(id, &before, at..at, by)
    }

    /// Lets a paragraph run the other way, with the spaces and signs in it. Text that stands at one side stands where
    /// its lines begin from then on, as it does in Word.
    pub fn turn(&mut self, id: NodeId, from_right: bool, by: Setting) -> Result<()> {
        let p = self.para(id)?;
        let before = sides(&p.text.chars().collect::<Vec<_>>(), by.bidi(&p));
        let style = by.formats.style_of(&p.props);
        let to = |p: &Props, c: ParaChange| by.formats.change_para(&style, by.cell, p, &c);
        let mut props = to(&p.props, ParaChange::FromRight(from_right));
        if matches!(by.formats.para(&props, by.cell).align, Align::Left | Align::Right) {
            props = to(&props, ParaChange::Align(if from_right { Align::Right } else { Align::Left }));
        }
        self.set_props(id, &props)?;
        self.restyle_mark(id, |m| by.change(&p, m, &CharChange::FromRight(from_right)))?;
        self.settle_sides(id, &before, p.len()..p.len(), by)
    }

    /// Lets spaces and signs run as the letters around them ask for now. `before` is what those asked for until now, of
    /// the text without `new`. What did not run that way stays.
    fn settle_sides(&mut self, id: NodeId, before: &[bool], new: Range<usize>, by: Setting) -> Result<()> {
        let p = self.para(id)?;
        let text: Vec<char> = p.text.chars().collect();
        let goal = sides(&text, by.bidi(&p));
        let usual = |at: usize| match at {
            _ if at < new.start => before.get(at).copied(),
            _ if at < new.end => None,
            _ => before.get(before.len() + at - text.len()).copied(),
        };
        let marked = !new.is_empty() || p.runs.iter().any(|r| by.marked(&p, r));
        for (at, r) in p.spans().filter(|(_, r)| r.obj.is_none()) {
            let now = by.marked(&p, r);
            if !now && !marked {
                continue;
            }
            let mut turn: Vec<Range<usize>> = Vec::new();
            for i in (at..at + r.len).filter(|i| goal[*i] != now && usual(*i).is_none_or(|u| u == now)) {
                match turn.last_mut() {
                    Some(t) if t.end == i => t.end += 1,
                    _ => turn.push(i..i + 1),
                }
            }
            let other = |r: &Run| by.change(&p, &r.props, &CharChange::FromRight(!now));
            turn.into_iter().try_for_each(|t| self.restyle(id, t, other))?;
        }
        Ok(())
    }

    /// Says in which language new text that runs from right to left is, where that is written with other letters now.
    fn tell_language(&mut self, id: NodeId, new: Range<usize>, by: Setting) -> Result<()> {
        let p = self.para(id)?;
        let style = by.formats.style_of(&p.props);
        let text: Vec<char> = p.text.chars().collect();
        for (at, r) in p.spans().filter(|(_, r)| r.obj.is_none()) {
            let own = at.max(new.start)..(at + r.len).min(new.end);
            if own.is_empty() || !by.marked(&p, r) {
                continue;
            }
            let now = by.formats.proofing(&style, by.cell, &r.props).language;
            let script = text[own.clone()].iter().find_map(|c| RtlScript::of(*c));
            if let Some(tag) = script.and_then(|s| s.other_language(now.as_deref())) {
                let change = CharChange::Language(tag.into());
                self.restyle(id, own, |r| by.change(&p, &r.props, &change))?;
            }
        }
        Ok(())
    }
}
