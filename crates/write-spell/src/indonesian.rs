//! How Indonesian makes words out of others. Dictionaries list the ones that are there already, but any verb can take
//! `-nya`, and any new word can take `me-` and `-kan`.
use crate::dictionary::Dictionary;

/// Right all the same: to go out, and to turn over.
const TOGETHER: [&str; 2] = ["keluar", "dibalik"];
/// Places are words of their own after `di` and `ke`, however much what comes out looks like a verb.
const PLACES: [&str; 44] = [
    "antara", "atas", "awal", "bagian", "balik", "bawah", "belakang", "bidang", "dalam", "daerah", "dekat", "depan",
    "hadapan", "jalan", "kalangan", "kampus", "kantor", "kelas", "kota", "luar", "lokasi", "mana", "masa", "muka",
    "negara", "pinggir", "rumah", "samping", "sana", "sebelah", "sekitar", "sekolah", "seluruh", "seputar", "sini",
    "sisi", "situ", "tahun", "tempat", "tengah", "tepi", "ujung", "wilayah", "dunia",
];
/// What stands before a word that is said twice, and only once.
const BEFORE_TWICE: [&str; 11] = ["ber", "ter", "se", "me", "ke", "di", "be", "mem", "men", "meng", "pe"];
const NUMBERS: [&str; 14] = [
    "dua", "tiga", "empat", "lima", "enam", "tujuh", "delapan", "sembilan", "sepuluh", "sebelas", "belasan", "puluhan",
    "seratus", "seribu",
];
/// Forms that are written together with what they are put before.
const BOUND: [&str; 62] = [
    "adi", "aero", "agro", "anti", "antar", "audio", "awa", "bi", "bio", "catur", "dasa", "de", "dwi", "eko", "eks",
    "ekstra", "elektro", "foto", "geo", "hidro", "hiper", "infra", "inter", "intra", "kilo", "ko", "kontra", "maha",
    "makro", "mega", "meta", "mikro", "mini", "mono", "multi", "neo", "non", "oto", "panca", "para", "pasca", "poli",
    "pra", "pro", "proto", "purna", "re", "semi", "sosio", "sub", "super", "supra", "swa", "tele", "termo", "trans",
    "tri", "tuna", "ultra", "uni", "nir", "pari",
];
/// First parts of two words that `ke-` and `-an`, or `per-` and `-an`, make into one.
const PAIRED: [&str; 14] = [
    "tidak", "salah", "aneka", "tata", "warga", "beda", "tanggung", "kurang", "lebih", "serba", "ikut", "sama",
    "kereta", "maha",
];

fn vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u')
}

/// Whether a word in small letters that the dictionary does not know is right by the rules.
pub(crate) fn accepts(d: &Dictionary, word: &str) -> bool {
    word.is_ascii() && word.len() > 2 && !is_wrong(d, word) && Rules(d).accept(word)
}

/// Whether a word is wrong even if the dictionary takes it: many write it so, or a space is missing.
pub(crate) fn is_wrong(d: &Dictionary, word: &str) -> bool {
    d.wrong.contains_key(word) || apart_from_place(word).is_some()
}

/// `dimana`, `kedepannya`: with the space that belongs there.
pub(crate) fn apart_from_place(word: &str) -> Option<String> {
    if TOGETHER.iter().any(|w| word.starts_with(w)) {
        return None;
    }
    let (first, rest) = ["di", "ke"].iter().find_map(|p| Some((p, word.strip_prefix(p)?)))?;
    is_place(rest).then(|| format!("{first} {rest}"))
}

fn is_place(word: &str) -> bool {
    let ends = ["", "nya", "ku", "mu", "lah", "kah"];
    ends.iter().filter_map(|e| word.strip_suffix(e)).any(|w| PLACES.contains(&w))
}

/// `mengkonsumsi`, `mempublikasikan`: the first letter of the word goes when `me-` or `pe-` comes before it.
pub(crate) fn with_nasal(word: &str) -> impl Iterator<Item = String> {
    let changes = [("ngk", "ng"), ("mp", "m"), ("ns", "ny"), ("nt", "n")];
    let rest = word.strip_prefix("me").map(|r| ("me", r)).or_else(|| Some(("pe", word.strip_prefix("pe")?)));
    let (first, rest) = rest.unwrap_or_default();
    changes.into_iter().filter_map(move |(old, new)| Some(format!("{first}{new}{}", rest.strip_prefix(old)?)))
}

struct Rules<'a>(&'a Dictionary);

impl Rules<'_> {
    fn known(&self, word: &str) -> bool {
        self.0.words.check(word)
    }

    fn is_common(&self, word: &str) -> bool {
        self.0.common.contains_key(word)
    }

    fn accept(&self, word: &str) -> bool {
        if let Some((first, second)) = word.split_once('-') {
            return self.said_twice(first, second);
        }
        (self.with_ending(word) || self.made(word)) && !self.lacks_a_letter(word)
    }

    /// Whether it is a well-known word but for a letter that is easily left out, where two words meet in one:
    /// `menunjukan`, `kekuasan`, `mengunakan`, `lainya`.
    fn lacks_a_letter(&self, w: &str) -> bool {
        let known = |w: String| self.known(&w) || self.is_common(w.as_str());
        if w.strip_suffix("nya").is_some_and(|b| !b.ends_with('n') && !self.is_common(b) && known(format!("{b}nnya"))) {
            return true;
        }
        let bare = ["nya", "ku", "mu"].iter().find_map(|e| w.strip_suffix(e)).unwrap_or(w);
        if self.known(bare) {
            return false;
        }
        if let Some(b) = bare.strip_suffix("an")
            && (known(format!("{b}aan"))
                || (b.ends_with('k') || ["me", "di"].iter().any(|p| b.starts_with(p)) && !b.ends_with("k"))
                    && known(format!("{b}kan")))
        {
            return true;
        }
        if let Some((p, rest)) = ["meng", "peng"].iter().find_map(|p| Some((p, bare.strip_prefix(p)?)))
            && !rest.starts_with('g')
            && known(format!("{p}g{rest}"))
        {
            return true;
        }
        // Or that has one too many: `berkerja`, `pergunungan`.
        if ["ber", "per"].iter().any(|p| bare.strip_prefix(p).is_some_and(|r| known(format!("{}{r}", &p[..2])))) {
            return true;
        }
        bare.strip_prefix("di").is_some_and(|r| !r.starts_with('i') && known(format!("dii{r}")))
    }

    /// A word with what is stuck to its end: whose it is, and what the sentence makes of it.
    fn with_ending(&self, word: &str) -> bool {
        let without = |ends: &[&str], least: usize| {
            ends.iter().find_map(|e| word.strip_suffix(e)).filter(|w| w.len() >= least).map(str::to_string)
        };
        let bare = |w: &str| self.is_common(w) || self.made(w) || w.len() > 6 && self.known(w);
        if let Some(w) = without(&["lah", "kah", "tah"], 3)
            && (bare(&w) || self.with_ending(&w))
        {
            return true;
        }
        without(&["nya", "ku", "mu"], 3).is_some_and(|w| bare(&w))
    }

    /// Something that a word is made from: listed, or a noun or the like that is made itself.
    fn stem(&self, w: &str) -> bool {
        let made = ["me", "di", "ber", "ter", "ke"].iter().any(|p| w.starts_with(p)) && !w.starts_with("ke");
        w.len() >= 3 && self.is_common(w) && (self.0.listed.contains(w) || !made)
    }

    /// With `-kan` or `-i` behind it, or without.
    fn verb(&self, w: &str) -> bool {
        self.stem(w) || self.long_verb(w)
    }

    fn long_verb(&self, w: &str) -> bool {
        let to = |end: &str| w.strip_suffix(end).is_some_and(|b| self.stem(b));
        to("kan") || to("i") && !w.ends_with("ii")
    }

    /// What `me-` or `pe-` was put before, which changes the first letter of some words.
    fn before_nasal(w: &str) -> Vec<String> {
        let mut out = Vec::new();
        let first = |s: &str| s.chars().next();
        let second = |s: &str| s.chars().nth(1);
        let cluster = |s: &str| second(s).is_some_and(|c| !vowel(c));
        if let Some(r) = w.strip_prefix("nge") {
            // Words with one vowel.
            if r.chars().filter(|c| vowel(*c)).count() == 1 {
                out.push(r.into());
            }
        }
        if let Some(r) = w.strip_prefix("ny") {
            out.push(format!("s{r}"));
        }
        if let Some(r) = w.strip_prefix("ng") {
            match first(r) {
                Some(c) if vowel(c) => out.extend([r.to_string(), format!("k{r}")]),
                Some('g' | 'h' | 'q' | 'x') => out.push(r.into()),
                Some('k') if cluster(r) => out.push(r.into()),
                _ => {}
            }
        }
        if let Some(r) = w.strip_prefix('m') {
            match first(r) {
                Some(c) if vowel(c) => out.push(format!("p{r}")),
                Some('b' | 'f' | 'v') => out.push(r.into()),
                Some('p') if cluster(r) || r.starts_with("per") => out.push(r.into()),
                _ => {}
            }
        }
        if let Some(r) = w.strip_prefix('n') {
            match first(r) {
                Some(c) if vowel(c) => out.push(format!("t{r}")),
                Some('c' | 'd' | 'j' | 'z') => out.push(r.into()),
                Some('t' | 's') if cluster(r) => out.push(r.into()),
                _ => {}
            }
        }
        if matches!(first(w), Some('l' | 'm' | 'n' | 'r' | 'w' | 'y')) {
            out.push(w.into());
        }
        out
    }

    /// A word that is made by the rules out of one that is known.
    fn made(&self, w: &str) -> bool {
        let long = |s: &&str| s.len() >= 3;
        if let Some(r) = w.strip_prefix("me").filter(long)
            && Self::before_nasal(r).iter().any(|b| self.verb(b) || self.per(b))
        {
            return true;
        }
        if let Some(r) = w.strip_prefix("di").filter(long)
            && (self.long_verb(r) || self.per(r) || self.active(r) || r.ends_with("si") && self.stem(r))
        {
            return true;
        }
        if let Some(r) = w.strip_prefix("pe").filter(long) {
            let of = |b: &str| self.stem(b) || b.strip_suffix("an").is_some_and(|b| self.stem(b));
            let short = r.strip_suffix("an").is_some_and(|r| Self::before_nasal(r).iter().any(|b| self.stem(b)));
            if short
                || r.len() > 3 && self.stem(r) && self.0.listed.contains(r)
                || Self::before_nasal(r).iter().any(|b| of(b))
            {
                return true;
            }
        }
        if let Some(r) = w.strip_prefix("per").filter(long)
            && r.strip_suffix("an").is_some_and(|b| self.stem(b) || self.pair(b))
        {
            return true;
        }
        if let Some(r) = w.strip_prefix("ber").filter(long)
            && !r.starts_with('r')
            && (self.stem(r) || r.strip_suffix("kan").or(r.strip_suffix("an")).is_some_and(|b| self.stem(b)))
        {
            return true;
        }
        if let Some(r) = w.strip_prefix("be").filter(|r| r.starts_with('r') && r.len() > 3)
            && self.stem(r)
        {
            return true;
        }
        if let Some(r) = w.strip_prefix("ter").filter(|r| r.len() > 3)
            && !r.starts_with('r')
            && self.verb(r)
        {
            return true;
        }
        if let Some(r) = w.strip_prefix("te").filter(|r| r.starts_with('r') && r.len() > 4)
            && self.verb(r)
        {
            return true;
        }
        // `kami tempatkan`: the verb without what stands before it.
        if (w.ends_with("kan") || w.ends_with('i')) && w.len() > 5 && self.active(w) {
            return true;
        }
        if let Some(b) = w.strip_prefix("ke").and_then(|r| r.strip_suffix("an"))
            && ["ber", "ter", "tidakber", "tidakter"].iter().any(|p| b.strip_prefix(p).is_some_and(|r| r.len() > 3))
            && self.known(b.strip_prefix("tidak").unwrap_or(b))
        {
            return true;
        }
        if let Some(r) = w.strip_prefix("ke").filter(long)
            && (NUMBERS.contains(&r)
                || r.strip_suffix("an").is_some_and(|b| b.len() > 3 && self.stem(b) || self.pair(b)))
        {
            return true;
        }
        if let Some(r) = w.strip_prefix("se").filter(|r| r.len() > 3)
            && self.stem(r)
        {
            return true;
        }
        if let Some(b) = w.strip_suffix("an").filter(|b| b.len() > 3)
            && (self.0.listed.contains(b) && self.is_common(b) || self.doubled(b))
        {
            return true;
        }
        BOUND.iter().any(|p| w.strip_prefix(p).is_some_and(|r| r.len() >= 4 && self.stem(r)))
    }

    /// `memper-`, `diper-`.
    fn per(&self, w: &str) -> bool {
        let two = |b: &str| b.strip_suffix("kan").is_some_and(|b| self.pair(b));
        w.strip_prefix("per").is_some_and(|b| b.len() >= 3 && self.verb(b) || two(b))
    }

    /// Whether the same with `me-` is a verb.
    fn active(&self, w: &str) -> bool {
        let rest = &w[w.chars().next().map_or(0, char::len_utf8)..];
        let forms = match w.as_bytes()[0] {
            b'p' => [format!("mem{rest}"), format!("mem{w}")],
            b't' => [format!("men{rest}"), format!("men{w}")],
            b's' => [format!("meny{rest}"), format!("men{w}")],
            b'k' => [format!("meng{rest}"), format!("meng{w}")],
            b'b' | b'f' | b'v' => [format!("mem{w}"), String::new()],
            b'c' | b'd' | b'j' | b'z' => [format!("men{w}"), format!("menge{w}")],
            b'l' | b'm' | b'n' | b'r' | b'w' | b'y' => [format!("me{w}"), format!("menge{w}")],
            _ => [format!("meng{w}"), String::new()],
        };
        let short = w.chars().filter(|c| vowel(*c)).count() == 1 && self.known(&format!("menge{w}"));
        short || forms.iter().any(|f| !f.is_empty() && self.known(f))
    }

    /// `berabad-abad`, `seolah-olahnya`, `menyebut-nyebut`, `dihubung-hubungkan`.
    fn said_twice(&self, first: &str, second: &str) -> bool {
        let right = |w: &str| self.known(w) || self.accept(w);
        let bare = |w: &str| ["annya", "nya", "an"].iter().find_map(|e| Some(w.strip_suffix(e)?.to_string()));
        if bare(second).is_some_and(|w| self.known(&format!("{first}-{w}"))) {
            return true;
        }
        BEFORE_TWICE.iter().filter_map(|p| Some((p, first.strip_prefix(p)?))).any(|(p, once)| {
            let more = second.strip_prefix(once);
            once.len() > 2
                && more.is_some_and(|m| ["", "kan", "i", "an", "nya", "annya", "kannya", "inya"].contains(&m))
                && (self.stem(once) || right(first) || right(&format!("{p}{second}")))
        })
    }

    /// `mempertanggungjawabkan`: two words between what is put before and behind.
    fn pair(&self, w: &str) -> bool {
        PAIRED.iter().any(|a| w.strip_prefix(a).is_some_and(|b| self.stem(b)))
    }

    /// `pepohon`, `dedaun`: many of something, before `-an`.
    fn doubled(&self, w: &str) -> bool {
        let mut c = w.chars();
        let (a, b) = (c.next(), c.next());
        b == Some('e') && c.clone().next() == a && a.is_some() && self.0.listed.contains(c.as_str())
    }
}
