//! Mistakes in the text: finding them, and what can be done about them.
use crate::{Error, Session, find::in_kind, look::shows, quran::is_surah_name};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};
use write_doc::{Filled, Pos, Proofing, Selection, Snapshot, format::Formats, model::*};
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

/// What the writer wants to keep as it is.
#[derive(Default)]
pub(crate) struct Ignored {
    /// Words in small letters, wherever they are.
    words: HashSet<String>,
    places: Vec<Place>,
}

/// A single place of a word.
struct Place {
    para: NodeId,
    word: String,
    /// What stands before and after it.
    beside: [String; 2],
}

impl Place {
    /// How many characters beside a word tell it from the same word elsewhere in the paragraph.
    const BESIDE: usize = 12;

    fn beside(p: &Para, m: &Mistake) -> [String; 2] {
        [p.plain_in(m.from.at.saturating_sub(Self::BESIDE)..m.from.at), p.plain_in(m.to.at..m.to.at + Self::BESIDE)]
    }

    /// Whether this is the place of a mistake. What is on one side of it may be another text by now.
    fn is_of(&self, p: &Para, m: &Mistake) -> bool {
        let same = |[a, b]: [String; 2]| a == self.beside[0] || b == self.beside[1];
        self.para == p.id && self.word == m.word && same(Self::beside(p, m))
    }
}

impl Ignored {
    fn has(&self, p: &Para, m: &Mistake) -> bool {
        !m.again && self.words.contains(&m.word.to_lowercase()) || self.places.iter().any(|o| o.is_of(p, m))
    }
}

/// How some text is read. Without an answer, one part of it is not as the other.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub language: Option<Arc<str>>,
    pub skip: Option<bool>,
}

/// What text can say that it is in: a language with a dictionary, or another one.
const TAGS: [Option<Language>; 4] =
    [Some(Language::Indonesian), Some(Language::American), Some(Language::British), None];

/// One number for each of [`TAGS`].
type Fits = [Fit; TAGS.len()];
/// What a document as a whole is in, for each of them.
type Said = [Option<Language>; TAGS.len()];

/// A paragraph that was read.
struct Read {
    para: Arc<Para>,
    /// The parts of it that no writer wrote.
    filled: Vec<Range<usize>>,
    fits: Fits,
    /// It is too short to tell what it is in, so that depends on the rest of the document.
    unsure: bool,
    found: Vec<Mistake>,
    /// Words in a language that there is no dictionary for.
    unread: usize,
}

/// All that was found in a document. What did not change since is not read again.
#[derive(Default)]
pub struct Proof {
    paras: IdMap<Read>,
    /// For each story.
    filled: Vec<Filled>,
    /// What it was read from: the document, its styles and the words that were added.
    of: Option<(Arc<Snapshot>, Arc<Formats>, usize)>,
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

/// The words of a paragraph with what each says that it is in, one of [`TAGS`], and where each letter is.
struct Words {
    all: Vec<(Word, Option<Language>)>,
    places: Vec<usize>,
    /// How many there are besides that nobody can look up.
    others: usize,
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
        let sum = |o: &Obj| o.name().starts_with("m:oMath");
        let stands = |r: &Run| r.obj.as_ref().is_some_and(|o| sum(o) || shows(r) && !hyphen(o));
        let seen = text.len();
        text.extend(p.spans().filter(|(_, r)| stands(r)).map(|(at, _)| (at, OBJECT)));
        if text.len() > seen {
            text.sort_by_key(|t| t.0);
        }
        let mut put = |r: Range<usize>, with: fn(char) -> char| {
            let from = text.partition_point(|t| t.0 < r.start);
            let to = text.partition_point(|t| t.0 < r.end);
            text[from..to].iter_mut().for_each(|t| t.1 = with(t.1));
        };
        filled.iter().for_each(|r| put(r.clone(), |_| OBJECT));
        let mut runs: Vec<(usize, Proofing)> = Vec::new();
        for (at, r) in p.spans().filter(|(_, r)| r.obj.is_none() && r.len > 0) {
            let how = self.proofing(&style, &r.props);
            if how.hidden {
                // What has a figure in it is no word, so none that some of its letters are hidden of is looked up.
                put(at..at + r.len, |c| if c.is_alphabetic() { '0' } else { c });
            }
            runs.push((at, how));
        }
        let slanted = runs.iter().all(|r| r.1.italic);
        let all: String = text.iter().map(|t| t.1).collect();
        let mut out = Vec::new();
        let mut others = 0;
        // The names of surahs are in no dictionary, and tell nothing about the language around them.
        for mut w in write_spell::words(&all).into_iter().filter(|w| !is_surah_name(&w.text)) {
            let at = text[w.from].0;
            let Some((_, how)) = runs[..runs.partition_point(|r| r.0 <= at)].last() else { continue };
            if how.skip {
                continue;
            }
            // Text that says nothing about its language is as likely to be English as anything.
            let tag = how.language.as_deref().unwrap_or("en-US");
            if Language::is_near(tag) {
                others += 1;
                continue;
            }
            w.apart = how.italic && !slanted;
            out.push((w, Language::of(tag)));
        }
        Words { all: out, places: text.into_iter().map(|t| t.0).collect(), others }
    }

    fn fits(&self, words: &Words) -> Fits {
        TAGS.map(|t| if self.by.guess { self.by.speller.fit(&words.of(t)) } else { Fit::default() })
    }

    /// Whether a paragraph has something to say about the language that it is in.
    fn is_sure(&self, words: &Words, fits: &Fits) -> bool {
        let sure = |(t, f): (&Option<Language>, &Fit)| {
            f.language(*t) != Speaks::TooLittle || !words.all.iter().any(|w| w.1 == *t)
        };
        !self.by.guess || TAGS.iter().zip(fits).all(sure)
    }

    /// Reads a paragraph, now that it is known what the document as a whole is in.
    fn read(&self, r: &mut Read, words: &Words, said: &Said) {
        let mut out = Vec::new();
        r.unread = words.others;
        for ((tagged, fit), said) in TAGS.into_iter().zip(r.fits).zip(said) {
            let mine = words.of(tagged);
            let language = match fit.language(tagged) {
                _ if !self.by.guess => tagged,
                Speaks::This(l) => Some(l),
                Speaks::Another => None,
                Speaks::TooLittle => said.map(|usual| fit.leaning(usual)),
            };
            let Some(language) = language else {
                r.unread += mine.len();
                continue;
            };
            out.extend(self.by.speller.check(language, &mine, self.by.guess).into_iter().map(|m| Mistake {
                from: Pos { para: r.para.id, at: words.places[m.word.from] },
                to: Pos { para: r.para.id, at: words.places[m.word.to - 1] + 1 },
                word: m.word.text,
                again: m.again,
                language,
            }));
        }
        out.sort_by_key(|m| m.from.at);
        r.found = out;
    }
}

impl Words {
    fn of(&self, tag: Option<Language>) -> Vec<Word> {
        self.all.iter().filter(|w| w.1 == tag).map(|w| w.0.clone()).collect()
    }
}

/// The letters of a text, by which words are found again however their signs are written.
fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect()
}

impl Proof {
    /// So many words that were added or taken out make it worth it to read everything again.
    const MANY: usize = 50;

    /// Reads what changed since the last time.
    fn update(&mut self, by: &Proofreading, snap: &Arc<Snapshot>, formats: &Arc<Formats>) {
        let version = by.speller.version();
        if let Some((was, old, since)) = &self.of {
            let alike = Arc::ptr_eq(old, formats) || formats.proofs_like(old);
            if alike && *since == version && Arc::ptr_eq(was, snap) {
                return;
            }
            let words: Vec<String> = by.speller.changed_since(*since).iter().map(|w| letters(w)).collect();
            let has = |r: &Read| {
                let text = letters(&r.para.plain());
                words.iter().any(|w| text.contains(w))
            };
            match alike && words.len() <= Self::MANY {
                true if words.is_empty() => {}
                true => self.paras.retain(|_, r| !has(r)),
                false => self.paras.clear(),
            }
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
                    Read { para: p.clone(), filled, fits, unsure, found: Vec::new(), unread: 0 }
                });
                self.paras.insert(p.id, read);
            }
        }
        let mut whole = Fits::default();
        for r in self.paras.values() {
            whole = std::array::from_fn(|n| whole[n] + r.fits[n]);
        }
        let mut said = TAGS;
        for (said, fit) in said.iter_mut().zip(whole) {
            *said = match fit.language(*said) {
                Speaks::This(l) => Some(l),
                Speaks::Another => None,
                Speaks::TooLittle => *said,
            };
        }
        if said != std::mem::replace(&mut self.said, said) {
            let fresh: HashSet<NodeId> = new.iter().map(|n| n.0).collect();
            let unsure = self.paras.values().filter(|r| r.unsure && !fresh.contains(&r.para.id));
            new.extend(unsure.map(|r| (r.para.id, reader.words(&r.para, &r.filled))));
        }
        for (id, words) in new {
            if let Some(r) = self.paras.get_mut(&id) {
                reader.read(r, &words, &said);
            }
        }
    }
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

    /// Whether the document was read as a whole, so that no more than what changes since is left. One that is not to
    /// be read is done as well.
    pub fn is_proofread(&self) -> bool {
        self.proofreading.is_none() || self.proof.borrow().of.is_some()
    }

    fn with_proof<T: Default>(&self, f: impl FnOnce(&mut Proof) -> T) -> T {
        let Some(by) = &self.proofreading else { return T::default() };
        let mut proof = self.proof.borrow_mut();
        proof.update(by, self.snapshot(), &self.layout().formats);
        f(&mut proof)
    }

    fn passes(&self, p: &Para, m: &Mistake) -> bool {
        !self.ignored.has(p, m)
    }

    /// How many words are in languages that there is no dictionary for.
    pub fn words_unread(&self) -> usize {
        self.with_proof(|proof| proof.paras.values().map(|r| r.unread).sum())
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
            let mine = |r: &'_ Read| r.found.iter().filter(|m| self.passes(&r.para, m)).cloned().collect::<Vec<_>>();
            let all = reads.filter(there).flat_map(mine);
            let all: Arc<[Mistake]> = all.collect();
            proof.all = Some(all.clone());
            all
        })
    }

    /// Whether the word is just being typed, so that it may still become a right one.
    fn is_typed(&self, m: &Mistake) -> bool {
        let head = self.selection.head;
        self.writing && head.para == m.from.para && m.from.at <= head.at && head.at <= m.to.at
    }

    /// The writer is done with the word at the caret.
    pub fn finish_word(&mut self) {
        self.writing = false;
    }

    /// How many mistakes there are, without a word that is just being typed.
    pub fn mistakes_left(&self) -> usize {
        self.mistakes().iter().filter(|m| !self.is_typed(m)).count()
    }

    /// The places in a paragraph to mark. A word that is just being typed is none of them.
    pub fn mistakes_in(&self, para: NodeId) -> Vec<Range<usize>> {
        if self.hides_mistakes() {
            return Vec::new();
        }
        self.with_proof(|proof| {
            let Some(r) = proof.paras.get(&para) else { return Vec::new() };
            let found = r.found.iter().filter(|m| !self.is_typed(m) && self.passes(&r.para, m));
            found.map(|m| m.from.at..m.to.at).collect()
        })
    }

    /// The mistake at a place, or right before or after it.
    pub fn mistake_at(&self, pos: Pos) -> Option<Mistake> {
        self.with_proof(|proof| {
            let r = proof.paras.get(&pos.para)?;
            let mut here = r.found.iter().filter(|m| m.from.at <= pos.at && pos.at <= m.to.at);
            here.find(|m| self.passes(&r.para, m)).cloned()
        })
    }

    /// The mistake that the caret is at, or that has all that is selected in it.
    pub fn mistake_chosen(&self) -> Option<Mistake> {
        let (from, to) = self.snapshot().ordered(self.selection)?;
        self.mistake_at(from).filter(|m| to.para == m.to.para && to.at <= m.to.at)
    }

    /// The mistake at the caret or where the selection begins, or else the next one. After the last comes the first.
    pub fn mistake_here(&self) -> Option<Mistake> {
        let (from, _) = self.snapshot().ordered(self.selection)?;
        let (all, snap) = (self.mistakes(), self.snapshot());
        let here = self.mistake_at(from).filter(|m| !self.is_typed(m) && all.contains(m));
        here.or_else(|| {
            let before = |a: Pos| a != from && snap.ordered(Selection { anchor: a, head: from }) == Some((a, from));
            let (passed, next) = all.split_at(all.partition_point(|m| before(m.from)));
            next.iter().chain(passed).find(|m| !self.is_typed(m)).cloned()
        })
    }

    pub fn select_mistake(&mut self, m: &Mistake) -> Result<(), Error> {
        self.check_mistake(m)?;
        self.doc.break_typing();
        self.stand(m.from, m.to, false);
        Ok(())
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

    /// Puts something else in place of a mistake. That is right from now on, whether a dictionary has it or not.
    pub fn correct(&mut self, m: &Mistake, with: &str) -> Result<(), Error> {
        self.check_mistake(m)?;
        self.replace_places(&[(m.from, m.to)], true, |_| with.into())?;
        let to = self.selection.head;
        let from = to.at.saturating_sub(with.chars().count());
        let new = self.with_proof(|proof| {
            let found = proof.paras.get(&to.para).map_or(&[][..], |r| &r.found);
            found.iter().filter(|m| from <= m.from.at && m.to.at <= to.at).cloned().collect::<Vec<_>>()
        });
        new.iter().for_each(|m| self.ignore_mistake(m));
        Ok(())
    }

    /// The same wherever the word is wrong.
    pub fn correct_all(&mut self, m: &Mistake, with: &str) -> Result<(), Error> {
        self.check_mistake(m)?;
        let Some(speller) = self.speller().cloned() else { return Ok(()) };
        let all = self.mistakes();
        let word = m.word.to_lowercase();
        let same: Vec<&Mistake> = all.iter().filter(|o| !o.again && o.word.to_lowercase() == word).collect();
        let places: Vec<(Pos, Pos)> = same.iter().map(|m| (m.from, m.to)).collect();
        // A capital that is there because a sentence begins is not for the other places, but that of a name is.
        let small = with.to_lowercase();
        let usual = if m.word != word && speller.knows(m.language, &small) { &*small } else { with };
        let of = |n: usize| if same[n].word == m.word { with.into() } else { in_kind(&same[n].word, usual) };
        self.replace_places(&places, false, of)?;
        let new = write_spell::words(with).into_iter().filter(|w| !speller.knows(m.language, &w.text));
        new.for_each(|w| self.ignore_mistakes(&w.text));
        Ok(())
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
        self.ignored.words.insert(word.to_lowercase());
        self.proof.borrow_mut().all = None;
    }

    /// Passes over this one, for as long as nothing changes around it.
    pub fn ignore_mistake(&mut self, m: &Mistake) {
        if let Some(p) = self.snapshot().para(m.from.para).cloned() {
            let beside = Place::beside(&p, m);
            self.ignored.places.push(Place { para: p.id, word: m.word.clone(), beside });
            self.proof.borrow_mut().all = None;
        }
    }

    /// Whether this document keeps the marks of mistakes out of sight.
    pub fn hides_mistakes(&self) -> bool {
        self.snapshot().hides_mistakes()
    }

    pub fn hide_mistakes(&mut self, hide: bool) -> Result<(), Error> {
        self.dress(|e| e.hide_mistakes(hide))
    }

    /// How the selected text is read, or else what would be typed at the caret.
    pub fn reading(&self) -> Reading {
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
