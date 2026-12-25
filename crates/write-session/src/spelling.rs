//! Mistakes in the text: finding them, and what can be done about them.
use crate::{Error, Session, look::shows};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};
use write_doc::{Filled, Pos, Proofing, Snapshot, format::Formats, model::*};
use write_layout::Area;
use write_spell::{Fit, Language, Speaks, Speller, Word};

/// What looks for mistakes, and how.
#[derive(Clone)]
pub struct Proofreading {
    pub speller: Arc<Speller>,
    /// Text that is plainly in another language than it says is read in that one.
    pub guess: bool,
}

/// A word that is wrong, or that is there twice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub from: Pos,
    pub to: Pos,
    pub word: String,
    /// It is right, but the word before it is the same.
    pub again: bool,
    pub language: Language,
}

/// How some text is read. Without an answer, one part of it is not as the other.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub language: Option<Arc<str>>,
    pub skip: Option<bool>,
}

/// One number for each language that text says it is in.
type Fits = [Fit; Language::ALL.len()];
/// What a document as a whole is in, by the language that it says.
type Said = [Option<Language>; Language::ALL.len()];

/// A paragraph that was read.
struct Read {
    para: Arc<Para>,
    /// The parts of it that no writer wrote.
    filled: Vec<Range<usize>>,
    fits: Fits,
    /// It is too short to tell what it is in, so that depends on the rest of the document.
    unsure: bool,
    found: Vec<Mistake>,
}

/// All that was found in a document. What did not change since is not read again.
#[derive(Default)]
pub struct Proof {
    paras: IdMap<Read>,
    /// For each story.
    filled: Vec<Filled>,
    /// What it was read from: the document, its styles and the words that were added.
    of: Option<(Arc<Snapshot>, Arc<Formats>, u64)>,
    said: Said,
    all: Option<Arc<[Mistake]>>,
}

/// A document to read somewhere else.
pub struct ProofWork {
    by: Proofreading,
    snap: Arc<Snapshot>,
    formats: Arc<Formats>,
}

impl ProofWork {
    pub fn run(self) -> Proof {
        let mut out = Proof::default();
        out.update(&self.by, &self.snap, &self.formats);
        out
    }
}

/// The words of a paragraph with the language that each says it is in, and where each letter is.
struct Words {
    all: Vec<(Word, Language)>,
    places: Vec<usize>,
}

/// Looks things up while a document is read. Most runs look like others.
struct Reader<'a> {
    by: &'a Proofreading,
    formats: &'a Formats,
    known: HashMap<(Arc<str>, Props), Proofing>,
}

impl Reader<'_> {
    fn proofing(&mut self, style: &Arc<str>, run: &Props) -> Proofing {
        let formats = self.formats;
        let key = (style.clone(), run.clone());
        self.known.entry(key).or_insert_with(|| formats.proofing(style, None, run)).clone()
    }

    fn words(&mut self, p: &Para, filled: &[Range<usize>]) -> Words {
        let style = self.formats.style_of(&p.props);
        let mut text: Vec<(usize, char)> = p.seen_in(0..usize::MAX);
        // What stands between letters without being one ends a word: a tab, a picture, the number of a note.
        let hyphen = |o: &Obj| matches!(o.name(), "w:softHyphen" | "w:noBreakHyphen");
        let stands = |r: &Run| shows(r) && r.obj.as_ref().is_some_and(|o| !hyphen(o));
        let seen = text.len();
        text.extend(p.spans().filter(|(_, r)| stands(r)).map(|(at, _)| (at, OBJECT)));
        if text.len() > seen {
            text.sort_by_key(|t| t.0);
        }
        for r in filled {
            let from = text.partition_point(|t| t.0 < r.start);
            let to = text.partition_point(|t| t.0 < r.end);
            text[from..to].iter_mut().for_each(|t| t.1 = OBJECT);
        }
        let runs: Vec<(usize, Proofing)> = p
            .spans()
            .filter(|(_, r)| r.obj.is_none() && r.len > 0)
            .map(|(at, r)| (at, self.proofing(&style, &r.props)))
            .collect();
        let slanted = runs.iter().all(|r| r.1.italic);
        let all: String = text.iter().map(|t| t.1).collect();
        let mut out = Vec::new();
        for mut w in write_spell::words(&all) {
            let at = text[w.from].0;
            let Some((_, how)) = runs[..runs.partition_point(|r| r.0 <= at)].last() else { continue };
            // Text that says nothing about its language is as likely to be English as anything.
            let language = how.language.as_deref().map_or(Some(Language::American), Language::of);
            if let Some(language) = language.filter(|_| !how.skip && !how.hidden) {
                w.apart = how.italic && !slanted;
                out.push((w, language));
            }
        }
        Words { all: out, places: text.into_iter().map(|t| t.0).collect() }
    }

    fn fits(&self, words: &Words) -> Fits {
        Language::ALL.map(|l| if self.by.guess { self.by.speller.fit(&words.of(l)) } else { Fit::default() })
    }

    /// Whether a paragraph has something to say about the language that it is in.
    fn is_sure(&self, words: &Words, fits: &Fits) -> bool {
        !self.by.guess
            || Language::ALL
                .iter()
                .all(|l| fits[*l as usize].language(*l) != Speaks::TooLittle || !words.all.iter().any(|w| w.1 == *l))
    }

    fn mistakes(&self, p: &Para, words: &Words, fits: &Fits, said: &Said) -> Vec<Mistake> {
        let mut out = Vec::new();
        for tagged in Language::ALL {
            let mine = words.of(tagged);
            let language = match fits[tagged as usize].language(tagged) {
                _ if !self.by.guess => Some(tagged),
                Speaks::This(l) => Some(l),
                Speaks::Another => None,
                Speaks::TooLittle => fits[tagged as usize].leaning(tagged).or(said[tagged as usize]),
            };
            let Some(language) = language.filter(|_| !mine.is_empty()) else { continue };
            out.extend(self.by.speller.check(language, &mine, self.by.guess).into_iter().map(|m| Mistake {
                from: Pos { para: p.id, at: words.places[m.word.from] },
                to: Pos { para: p.id, at: words.places[m.word.to - 1] + 1 },
                word: m.word.text,
                again: m.again,
                language,
            }));
        }
        out.sort_by_key(|m| m.from.at);
        out
    }
}

impl Words {
    fn of(&self, language: Language) -> Vec<Word> {
        self.all.iter().filter(|w| w.1 == language).map(|w| w.0.clone()).collect()
    }
}

impl Proof {
    /// Reads what changed since the last time.
    fn update(&mut self, by: &Proofreading, snap: &Arc<Snapshot>, formats: &Arc<Formats>) {
        let version = by.speller.version();
        let same = |of: &(Arc<Snapshot>, Arc<Formats>, u64)| Arc::ptr_eq(&of.1, formats) && of.2 == version;
        if !self.of.as_ref().is_some_and(same) {
            self.paras.clear();
        } else if self.of.as_ref().is_some_and(|of| Arc::ptr_eq(&of.0, snap)) {
            return;
        }
        self.of = Some((snap.clone(), formats.clone(), version));
        self.all = None;
        let mut reader = Reader { by, formats, known: HashMap::new() };
        let mut before = std::mem::take(&mut self.paras);
        let mut new = Vec::new();
        self.filled.resize_with(snap.stories.len(), Filled::default);
        for (story, known) in snap.stories.iter().zip(&mut self.filled).filter(|s| !s.0.part.contains("comments")) {
            let paras = story.paras();
            let filled = known.of(&paras);
            for (p, filled) in paras.into_iter().zip(filled) {
                let old = before.remove(&p.id).filter(|r| Arc::ptr_eq(&r.para, p) && r.filled == filled);
                let read = old.unwrap_or_else(|| {
                    let words = reader.words(p, &filled);
                    let fits = reader.fits(&words);
                    let unsure = !reader.is_sure(&words, &fits);
                    new.push((p.id, words));
                    Read { para: p.clone(), filled, fits, unsure, found: Vec::new() }
                });
                self.paras.insert(p.id, read);
            }
        }
        let mut whole = Fits::default();
        for r in self.paras.values() {
            whole = std::array::from_fn(|n| whole[n] + r.fits[n]);
        }
        let said = Language::ALL.map(|l| match whole[l as usize].language(l) {
            Speaks::This(l) => Some(l),
            Speaks::Another => None,
            Speaks::TooLittle => Some(l),
        });
        if said != std::mem::replace(&mut self.said, said) {
            let fresh: HashSet<NodeId> = new.iter().map(|n| n.0).collect();
            let unsure = self.paras.values().filter(|r| r.unsure && !fresh.contains(&r.para.id));
            new.extend(unsure.map(|r| (r.para.id, reader.words(&r.para, &r.filled))));
        }
        for (id, words) in new {
            if let Some(r) = self.paras.get_mut(&id) {
                r.found = reader.mistakes(&r.para, &words, &r.fits, &said);
            }
        }
    }
}

/// A correction for another place with the same mistake, which has a capital there or not.
fn in_kind(found: &str, word: &str, with: &str) -> String {
    let is_large = |w: &str| w.starts_with(char::is_uppercase);
    let mut rest = with.chars();
    let Some(first) = rest.next().filter(|_| is_large(found) != is_large(word)) else { return with.into() };
    let first: String = if is_large(found) { first.to_uppercase().collect() } else { first.to_lowercase().collect() };
    first + rest.as_str()
}

impl Session {
    /// Looks for mistakes from now on, or no longer.
    pub fn proofread(&mut self, by: Option<Proofreading>) {
        self.proofreading = by;
        self.proof.take();
    }

    /// What knows the words, if anything does.
    pub fn speller(&self) -> Option<&Arc<Speller>> {
        self.proofreading.as_ref().map(|p| &p.speller)
    }

    /// The document, for reading it all in one go where nobody waits for it. `None` when that was done before.
    pub fn proof_work(&self) -> Option<ProofWork> {
        let by = self.proofreading.clone().filter(|_| self.proof.borrow().of.is_none())?;
        Some(ProofWork { by, snap: self.snapshot().clone(), formats: self.layout().formats.clone() })
    }

    pub fn take_proof(&self, proof: Proof) {
        *self.proof.borrow_mut() = proof;
    }

    /// Whether there is nothing to do for a document that is not to be read, or that was read.
    pub fn is_proofread(&self) -> bool {
        self.proofreading.is_none() || self.proof.borrow().of.is_some()
    }

    fn with_proof<T: Default>(&self, f: impl FnOnce(&mut Proof) -> T) -> T {
        let Some(by) = &self.proofreading else { return T::default() };
        let mut proof = self.proof.borrow_mut();
        proof.update(by, self.snapshot(), &self.layout().formats);
        f(&mut proof)
    }

    fn passes(&self, m: &Mistake) -> bool {
        m.again || !self.ignored.contains(&m.word.to_lowercase())
    }

    /// Every mistake in the text and the notes, in order.
    pub fn mistakes(&self) -> Arc<[Mistake]> {
        self.with_proof(|proof| {
            if let Some(all) = &proof.all {
                return all.clone();
            }
            let paras = self.snapshot().stories.iter().flat_map(|s| s.paras());
            let reads = paras.filter_map(|p| proof.paras.get(&p.id)).filter(|r| !r.found.is_empty());
            let there = |r: &&Read| matches!(self.layout().area_of(r.para.id), Some(Area::Body | Area::Note));
            let all = reads.filter(there).flat_map(|r| &r.found).filter(|m| self.passes(m)).cloned();
            let all: Arc<[Mistake]> = all.collect();
            proof.all = Some(all.clone());
            all
        })
    }

    /// The places in a paragraph to mark. A word that is just being typed is none of them.
    pub fn mistakes_in(&self, para: NodeId) -> Vec<Range<usize>> {
        if self.hides_mistakes() {
            return Vec::new();
        }
        let head = self.selection.head;
        let typed = |m: &Mistake| self.writing && head.para == para && m.from.at <= head.at && head.at <= m.to.at;
        self.with_proof(|proof| {
            let found = proof.paras.get(&para).into_iter().flat_map(|r| &r.found);
            found.filter(|m| self.passes(m) && !typed(m)).map(|m| m.from.at..m.to.at).collect()
        })
    }

    /// The mistake at a place, or right before or after it.
    pub fn mistake_at(&self, pos: Pos) -> Option<Mistake> {
        self.with_proof(|proof| {
            let mut found = proof.paras.get(&pos.para)?.found.iter().filter(|m| self.passes(m));
            found.find(|m| m.from.at <= pos.at && pos.at <= m.to.at).cloned()
        })
    }

    /// Selects the next mistake, or the one before. After the last comes the first.
    pub fn next_mistake(&mut self, back: bool) -> Option<Mistake> {
        let all = self.mistakes();
        let places: Vec<(Pos, Pos)> = all.iter().map(|m| (m.from, m.to)).collect();
        let n = self.among(&places, back)?;
        self.doc.break_typing();
        self.stand(places[n].0, places[n].1, false);
        Some(all[n].clone())
    }

    /// What may have been meant, the best first.
    pub fn suggestions(&self, m: &Mistake) -> Vec<String> {
        let speller = self.speller().filter(|_| !m.again);
        speller.map_or(Vec::new(), |s| s.suggest(m.language, &m.word))
    }

    fn check_mistake(&self, m: &Mistake) -> Result<(), Error> {
        if self.mistake_at(m.from).as_ref() == Some(m) { Ok(()) } else { Err(Error::NoMistake) }
    }

    /// Puts something else in place of a mistake.
    pub fn correct(&mut self, m: &Mistake, with: &str) -> Result<(), Error> {
        self.check_mistake(m)?;
        self.replace_places(&[(m.from, m.to)], true, |_| with.into())
    }

    /// The same wherever the word is wrong. Tells how often that was.
    pub fn correct_all(&mut self, m: &Mistake, with: &str) -> Result<usize, Error> {
        self.check_mistake(m)?;
        let all = self.mistakes();
        let word = m.word.to_lowercase();
        let same: Vec<&Mistake> = all.iter().filter(|o| !o.again && o.word.to_lowercase() == word).collect();
        let places: Vec<(Pos, Pos)> = same.iter().map(|m| (m.from, m.to)).collect();
        self.replace_places(&places, false, |n| in_kind(&same[n].word, &m.word, with))?;
        Ok(places.len())
    }

    /// Takes a word out that is there twice, with the space before it.
    pub fn remove_mistake(&mut self, m: &Mistake) -> Result<(), Error> {
        self.check_mistake(m)?;
        let Some(p) = self.snapshot().para(m.from.para) else { return Ok(()) };
        let before = p.seen_in(0..m.from.at).into_iter().rev().find(|(_, c)| !c.is_whitespace());
        let from = before.filter(|_| m.again).map_or(m.from.at, |(at, _)| at + 1);
        self.replace_places(&[(Pos { at: from, ..m.from }, m.to)], true, |_| String::new())
    }

    /// Passes over a word everywhere until the document is closed.
    pub fn ignore_mistakes(&mut self, word: &str) {
        self.ignored.insert(word.to_lowercase());
        self.proof.borrow_mut().all = None;
    }

    /// Whether this document keeps the marks of mistakes out of sight.
    pub fn hides_mistakes(&self) -> bool {
        self.snapshot().hides_mistakes()
    }

    pub fn hide_mistakes(&mut self, hide: bool) -> Result<(), Error> {
        self.dress(|e| e.hide_mistakes(hide))
    }

    /// How the selected text is read, or else what would be typed at the caret.
    pub fn proofing(&self) -> Reading {
        let formats = &self.layout().formats;
        let mut all: Vec<Proofing> = Vec::new();
        let mut seen = HashSet::new();
        for p in self.parts() {
            let mut add = |props: &Props| {
                if seen.insert((p.place(), props.clone())) {
                    all.push(formats.proofing(&p.style, p.cell.as_deref(), props));
                }
            };
            if self.any_selected() {
                p.runs().for_each(|r| add(&r.props));
            } else {
                add(&self.typing());
            }
        }
        let Some(first) = all.first() else { return Reading::default() };
        Reading {
            language: first.language.clone().filter(|l| all.iter().all(|p| p.language.as_ref() == Some(l))),
            skip: all.iter().all(|p| p.skip == first.skip).then_some(first.skip),
        }
    }
}
