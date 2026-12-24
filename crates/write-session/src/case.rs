//! Changing the case of letters.
use crate::{Error, Session, Unit, look::shows};
use write_doc::Pos;

/// How letters are to be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    /// The first letter of each sentence is a capital.
    Sentence,
    Lower,
    Upper,
    /// The first letter of each word is a capital.
    Words,
    /// Capitals become small letters, and the other way round.
    Swap,
}

/// What a letter begins.
#[derive(Clone, Copy, PartialEq)]
enum Begins {
    Nothing,
    Word,
    /// The end of a sentence was there, so that a space makes a new one.
    Ending,
    Sentence,
}

/// The capital or the small letter for one that was typed. What would become several letters stays, as in
/// Word.
fn turned(c: char, up: bool, dotless: bool) -> char {
    fn only(mut all: impl Iterator<Item = char>) -> Option<char> {
        all.next().filter(|_| all.next().is_none())
    }
    match (c, up) {
        // Turkish and its neighbours have an i with a dot and one without.
        ('i', true) if dotless => 'İ',
        ('I', false) if dotless => 'ı',
        ('İ', false) => 'i',
        _ if up => only(c.to_uppercase()).unwrap_or(c),
        _ => only(c.to_lowercase()).unwrap_or(c),
    }
}

impl Session {
    /// Writes the selected letters in another case. With only a caret, that is the word that it is at.
    pub fn change_case(&mut self, to: Case) -> Result<(), Error> {
        let mut parts = self.parts();
        if !self.any_selected() {
            let (Some(p), Some(word)) = (parts.first_mut(), self.word_at_caret()) else { return Ok(()) };
            p.range = word;
        }
        let formats = self.layout().formats.clone();
        let mut new = Vec::new();
        for p in &parts {
            let mut begins = Begins::Sentence;
            let letters: Vec<char> = p.para.text.chars().collect();
            for (at, r) in p.para.spans().filter(|(at, r)| at + r.len > p.range.start && *at < p.range.end) {
                if r.obj.is_some() {
                    // What does not show stands in no word's way.
                    if shows(r) && begins == Begins::Ending {
                        begins = Begins::Sentence;
                    } else if shows(r) && begins == Begins::Nothing {
                        begins = Begins::Word;
                    }
                    continue;
                }
                let lang = formats.run(&p.style, p.cell.as_deref(), &r.props).lang;
                let dotless = ["tr", "az"].contains(&lang.split('-').next().unwrap_or_default());
                // The letters that change, as they stand next to each other.
                let mut change: Option<(usize, String)> = None;
                let there = at.max(p.range.start)..(at + r.len).min(p.range.end);
                for (i, &c) in there.clone().zip(&letters[there]) {
                    let up = match to {
                        Case::Lower => false,
                        Case::Upper => true,
                        Case::Swap => !c.is_uppercase(),
                        Case::Words => begins != Begins::Nothing,
                        Case::Sentence => begins == Begins::Sentence,
                    };
                    begins = match c {
                        _ if c.is_alphanumeric() => Begins::Nothing,
                        '.' | '!' | '?' | '…' => Begins::Ending,
                        // These belong to the word that they are in.
                        '\'' | '’' if begins == Begins::Nothing => Begins::Nothing,
                        _ if c.is_whitespace() && begins == Begins::Ending => Begins::Sentence,
                        // As in “Come!” with what is around it.
                        _ if matches!(begins, Begins::Ending | Begins::Sentence) => begins,
                        _ => Begins::Word,
                    };
                    let c = (c, turned(c, up, dotless));
                    match &mut change {
                        _ if c.0 == c.1 => new.extend(change.take().map(|(a, t)| (p.para.id, a, t, r.props.clone()))),
                        Some((_, t)) => t.push(c.1),
                        None => change = Some((i, c.1.into())),
                    }
                }
                new.extend(change.map(|(a, t)| (p.para.id, a, t, r.props.clone())));
            }
        }
        if new.is_empty() {
            return Ok(());
        }
        self.dress(|e| {
            for (para, at, text, props) in &new {
                e.replace_text(Pos { para: *para, at: *at }, at + text.chars().count(), text, Some(props))?;
            }
            Ok(())
        })
    }

    /// Goes from small letters to capitals, to capitals where words or sentences begin, and back.
    pub fn next_case(&mut self) -> Result<(), Error> {
        let mut text = String::new();
        if self.any_selected() {
            self.parts().iter().for_each(|p| text.push_str(&p.para.plain_in(p.range.clone())));
        } else if let (Some(p), Some(word)) = (self.parts().first(), self.word_at_caret()) {
            text = p.para.plain_in(word);
        }
        let some = |f: fn(char) -> bool| text.chars().any(f);
        let begins = if text.contains(['.', '!', '?']) { Case::Sentence } else { Case::Words };
        let order = match (some(char::is_lowercase), some(char::is_uppercase)) {
            (false, false) => return Ok(()),
            (true, false) => [Case::Upper, begins],
            (false, true) => [begins, Case::Lower],
            (true, true) => [Case::Lower, Case::Upper],
        };
        // For a single letter some of the cases are the same.
        let before = self.snapshot().clone();
        for case in order {
            self.change_case(case)?;
            if !std::sync::Arc::ptr_eq(&before, self.snapshot()) {
                break;
            }
        }
        Ok(())
    }

    /// The word that the caret is in, or that begins or ends at it.
    pub(crate) fn word_at_caret(&self) -> Option<std::ops::Range<usize>> {
        let head = self.selection().head;
        let a = self.around(head.para)?;
        let at = a.stops.snap(head.at);
        let words = a.pieces(Unit::Word).into_iter().filter(|(_, space)| !space).map(|w| w.0);
        let mut there = words.filter(|r| r.start <= at && at <= r.end);
        // Of two that meet at the caret, one may be a sign.
        let letters = |r: &std::ops::Range<usize>| {
            let text = self.snapshot().para(head.para).map(|p| p.plain_in(r.clone()));
            text.is_some_and(|t| t.chars().any(char::is_alphanumeric))
        };
        there.find(letters)
    }
}
