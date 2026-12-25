//! What is written, as a row of pieces with brackets around those that look or behave alike.
use std::borrow::Cow;

/// How letters look, one thing at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Italic(bool),
    Bold(bool),
    SmallCaps(bool),
    Underline(bool),
    Light,
    Oblique,
    Raised,
    Lowered,
    Level,
    /// Nothing that is around it.
    Plain,
}

/// Where a part of an entry of the bibliography stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Display {
    Block,
    LeftMargin,
    RightInline,
    Indent,
}

/// What a part of a cite is, for what is done with it later.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Part {
    /// The first names of a cite with their label, or what stands in for them.
    Names,
    /// Those names alone.
    People,
    /// One of those names.
    Name,
    /// The number of the source in the bibliography.
    Number,
    /// The letter after a year.
    Letter,
    /// A year with its letter.
    Year,
    /// The page or other place in the source.
    Locator,
    /// A word of the language.
    Term,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Wrap {
    Look(Look),
    /// The same, from a mark in the text of a field: within letters that look so already, it turns them back.
    Mark(Look),
    /// Between quotation marks, which ones depends on how deep it is.
    Quoted,
    /// The case of its letters stays as it is.
    AsIs,
    Display(Display),
    Part(Part),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Tok {
    Open(Wrap),
    Close,
    Text(String),
}

/// A row of pieces. Every bracket in it is closed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Toks(pub Vec<Tok>);

impl Toks {
    pub fn text(s: impl Into<String>) -> Toks {
        let s = s.into();
        Toks(if s.is_empty() { vec![] } else { vec![Tok::Text(s)] })
    }

    /// Whether nothing of it is to be seen.
    pub fn is_empty(&self) -> bool {
        !self.0.iter().any(|t| matches!(t, Tok::Text(s) if !s.is_empty()))
    }

    pub fn push(&mut self, more: Toks) {
        self.0.extend(more.0);
    }

    pub fn wrap(self, w: Wrap) -> Toks {
        if self.is_empty() {
            return Toks::default();
        }
        let mut out = Vec::with_capacity(self.0.len() + 2);
        out.push(Tok::Open(w));
        out.extend(self.0);
        out.push(Tok::Close);
        Toks(out)
    }

    /// All of the letters, without how they look.
    pub fn plain(&self) -> String {
        self.0.iter().filter_map(|t| if let Tok::Text(s) = t { Some(s.as_str()) } else { None }).collect()
    }

    /// The place of the bracket that closes the one at `open`.
    pub fn close_of(&self, open: usize) -> usize {
        let mut deep = 0;
        for (n, t) in self.0.iter().enumerate().skip(open) {
            match t {
                Tok::Open(_) => deep += 1,
                Tok::Close => {
                    deep -= 1;
                    if deep == 0 {
                        return n;
                    }
                }
                Tok::Text(_) => {}
            }
        }
        self.0.len() - 1
    }

    /// The first part of this kind, with its brackets.
    pub fn find(&self, part: Part) -> Option<std::ops::Range<usize>> {
        let at = self.0.iter().position(|t| *t == Tok::Open(Wrap::Part(part)))?;
        Some(at..self.close_of(at) + 1)
    }

    pub fn part(&self, range: std::ops::Range<usize>) -> Toks {
        Toks(self.0[range].to_vec())
    }

    pub fn first_char(&self) -> Option<char> {
        self.0.iter().find_map(|t| if let Tok::Text(s) = t { s.chars().next() } else { None })
    }

    pub fn last_char(&self) -> Option<char> {
        self.0.iter().rev().find_map(|t| if let Tok::Text(s) = t { s.chars().next_back() } else { None })
    }

    /// Joins the ones that are not empty.
    pub fn join(all: impl IntoIterator<Item = Toks>, between: &str) -> Toks {
        let mut out = Toks::default();
        for t in all.into_iter().filter(|t| !t.is_empty()) {
            if !out.is_empty() {
                out.push(Toks::text(between));
            }
            out.push(t);
        }
        out
    }
}

// --- Text with marks in it -------------------------------------------------------------------------

/// A mark that a field of a source can have in its text.
fn tag(s: &str) -> Option<(Option<Wrap>, usize)> {
    const TAGS: [(&str, Option<Wrap>); 14] = [
        ("<i>", Some(Wrap::Mark(Look::Italic(true)))),
        ("<b>", Some(Wrap::Mark(Look::Bold(true)))),
        ("<sc>", Some(Wrap::Mark(Look::SmallCaps(true)))),
        ("<sup>", Some(Wrap::Mark(Look::Raised))),
        ("<sub>", Some(Wrap::Mark(Look::Lowered))),
        ("<em>", Some(Wrap::Mark(Look::Italic(true)))),
        ("<strong>", Some(Wrap::Mark(Look::Bold(true)))),
        ("</i>", None),
        ("</b>", None),
        ("</sc>", None),
        ("</sup>", None),
        ("</sub>", None),
        ("</span>", None),
        ("</em>", None),
    ];
    if let Some((t, w)) = TAGS.iter().find(|(t, _)| s.starts_with(t)) {
        return Some((*w, t.len()));
    }
    if s.starts_with("</strong>") {
        return Some((None, 9));
    }
    let end = s.strip_prefix("<span ")?.find('>')? + 7;
    let said: String = s[..end].chars().filter(|c| !c.is_whitespace()).collect();
    let wrap = if said.contains("nocase") {
        Wrap::AsIs
    } else if said.contains("small-caps") {
        Wrap::Mark(Look::SmallCaps(true))
    } else if said.contains("nodecor") {
        Wrap::Look(Look::Plain)
    } else {
        return None;
    };
    Some((Some(wrap), end))
}

/// The name in a mark, for finding the pairs.
fn tag_name(s: &str) -> &str {
    s.trim_start_matches(['<', '/']).split([' ', '>']).next().unwrap_or("")
}

#[derive(Debug)]
enum Bit {
    Char(char),
    Open(Wrap, &'static str, String),
    Close(&'static str, String),
    /// A sign that can begin or end a quotation.
    Quote {
        sign: char,
        opens: bool,
        closes: bool,
    },
}

const NAMES: [&str; 9] = ["i", "b", "sc", "sup", "sub", "span", "em", "strong", ""];

/// Which sign closes a quotation that this one opens.
fn closing(c: char) -> &'static [char] {
    match c {
        '"' => &['"'],
        '\'' => &['\'', '’'],
        '“' | '„' => &['”', '“'],
        '‘' | '‚' => &['’', '\'', '‘'],
        '«' => &['»'],
        '»' => &['«'],
        '‹' => &['›'],
        _ => &[],
    }
}

/// Reads text that can have marks for how it looks, and quotation marks. Those that have no other half stay as text.
pub(crate) fn rich(s: &str) -> Toks {
    let turned = raised(s);
    if turned.0.len() > 1 {
        return Toks(
            turned.0.into_iter().flat_map(|t| if let Tok::Text(s) = t { rich(&s).0 } else { vec![t] }).collect(),
        );
    }
    if !s.contains(['<', '"', '\'', '“', '”', '‘', '’']) {
        return Toks::text(s);
    }
    let mut bits = Vec::new();
    let mut at = 0;
    // The last letter before, whatever marks are between.
    let mut before: Option<char> = None;
    while at < s.len() {
        let rest = &s[at..];
        if let Some((wrap, len)) = tag(rest) {
            let name = NAMES.iter().find(|n| **n == tag_name(rest)).copied().unwrap_or("");
            let said = rest[..len].to_string();
            bits.push(match wrap {
                Some(w) => Bit::Open(w, name, said),
                None => Bit::Close(name, said),
            });
            at += len;
            continue;
        }
        let c = rest.chars().next().expect("there is more");
        at += c.len_utf8();
        if !matches!(c, '"' | '\'' | '“' | '”' | '‘' | '’') {
            bits.push(Bit::Char(c));
            before = Some(c);
            continue;
        }
        let mut next = &s[at..];
        while let Some((_, len)) = tag(next) {
            next = &next[len..];
        }
        let next = next.chars().next();
        let gap = |c: Option<char>| c.is_none_or(|c| c.is_whitespace());
        let starts = gap(before) || before.is_some_and(|c| "([{-—–/“‘«„‚‹\"'¿¡".contains(c));
        let ends = gap(next) || next.is_some_and(|c| !c.is_alphanumeric() && !"([{“‘«„‚‹".contains(c));
        let (opens, closes) = match c {
            '"' => (starts && !gap(next), ends && !gap(before) || !starts),
            '\'' => (starts && !gap(next), ends && !gap(before)),
            '“' => (true, false),
            '‘' => (starts, false),
            '”' => (false, true),
            '’' => (false, ends),
            _ => (false, false),
        };
        bits.push(Bit::Quote { sign: c, opens, closes });
        before = Some(c);
    }
    // The pairs, where the last one that was opened is closed first.
    let mut open: Vec<usize> = Vec::new();
    let mut pair = vec![None; bits.len()];
    for n in 0..bits.len() {
        match &bits[n] {
            Bit::Open(..) => open.push(n),
            Bit::Close(name, _) => {
                let hit = open.iter().rposition(|o| matches!(&bits[*o], Bit::Open(_, b, _) if b == name));
                if let Some(i) = hit {
                    let o = open[i];
                    (pair[o], pair[n]) = (Some(true), Some(false));
                    open.truncate(i);
                }
            }
            Bit::Quote { sign, opens, closes } => {
                let hit = open.last().copied().filter(|o| {
                    *closes && matches!(&bits[*o], Bit::Quote { sign: b, .. } if closing(*b).contains(sign))
                });
                // One that was opened further out can be closed too, past quotation marks that stay open.
                let hit = hit.or_else(|| {
                    let quotes = open.iter().rev().take_while(|o| matches!(bits[**o], Bit::Quote { .. }));
                    let fits =
                        |o: &&usize| matches!(&bits[**o], Bit::Quote { sign: b, .. } if closing(*b).contains(sign));
                    quotes.copied().collect::<Vec<_>>().iter().find(fits).copied().filter(|_| *closes)
                });
                if let Some(o) = hit {
                    (pair[o], pair[n]) = (Some(true), Some(false));
                    open.truncate(open.iter().position(|x| *x == o).expect("it is there"));
                } else if *opens {
                    open.push(n);
                }
            }
            Bit::Char(_) => {}
        }
    }
    let mut out = Toks::default();
    let mut text = String::new();
    for (bit, pair) in bits.into_iter().zip(pair) {
        let tok = match (bit, pair) {
            (Bit::Char(c), _) => {
                text.push(c);
                continue;
            }
            (Bit::Open(w, ..), Some(_)) => Tok::Open(w),
            (Bit::Quote { .. }, Some(true)) => Tok::Open(Wrap::Quoted),
            (_, Some(_)) => Tok::Close,
            (Bit::Open(_, _, said) | Bit::Close(_, said), None) => {
                text.push_str(&said);
                continue;
            }
            (Bit::Quote { sign, .. }, None) => {
                text.push(if sign == '\'' || sign == '‘' { '’' } else { sign });
                continue;
            }
        };
        if !text.is_empty() {
            out.0.push(Tok::Text(std::mem::take(&mut text)));
        }
        out.0.push(tok);
    }
    if !text.is_empty() {
        out.0.push(Tok::Text(text));
    }
    out
}

/// Makes the letters that are raised or lowered by themselves usual ones that are raised or lowered, as few fonts have
/// them.
pub(crate) fn raised(s: &str) -> Toks {
    const UP: (&str, &str) = (
        "ªº²³¹⁰ⁱ⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿʰʲʳʷʸˡˢˣᴬᴮᴰᴱᴳᴴᴵᴶᴷᴸᴹᴺᴼᴾᴿᵀᵁᵂᵃᵇᵈᵉᵍᵏᵐᵒᵖᵗᵘᵛᶜᶠᶻ",
        "ao2310i456789+−=()nhjrwylsxABDEGHIJKLMNOPRTUWabdegkmoptuvcfz",
    );
    const DOWN: (&str, &str) = ("₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎", "0123456789+−=()");
    let find = |all: (&str, &str), c: char| all.0.chars().position(|a| a == c).and_then(|n| all.1.chars().nth(n));
    let mut out = Toks::default();
    let mut text = String::new();
    let mut now = None;
    for c in s.chars() {
        let up = find(UP, c).map(|c| (c, Some(Look::Raised)));
        let (c, look) = up.or_else(|| find(DOWN, c).map(|c| (c, Some(Look::Lowered)))).unwrap_or((c, None));
        if look != now && !text.is_empty() {
            let t = Toks::text(std::mem::take(&mut text));
            out.push(if let Some(l) = now { t.wrap(Wrap::Look(l)) } else { t });
        }
        now = look;
        text.push(c);
    }
    let t = Toks::text(text);
    out.push(if let Some(l) = now { t.wrap(Wrap::Look(l)) } else { t });
    out
}

// --- Where pieces meet -----------------------------------------------------------------------------

/// What two signs become that come after each other.
fn meet(a: char, b: char) -> Option<Cow<'static, str>> {
    let s = match (a, b) {
        ('!', '.' | ':') | ('!', '!') => "!",
        ('?', '.' | ':') | ('?', '?') => "?",
        ('.', '.') => ".",
        (':', '.' | ':') => ":",
        (';', '.' | ':' | ';') => ";",
        (':' | ';', '!') => "!",
        (':' | ';', '?') => "?",
        (',', ',') => ",",
        _ => return None,
    };
    Some(Cow::Borrowed(s))
}

fn last_text(all: &[Tok]) -> Option<usize> {
    all.iter().rposition(|t| matches!(t, Tok::Text(s) if !s.is_empty()))
}

/// Puts the signs right where pieces meet: none twice, no two spaces, and commas and periods within quotation marks
/// where the language has them there.
pub(crate) fn meet_all(all: Toks, inside: bool) -> Toks {
    let mut out: Vec<Tok> = Vec::with_capacity(all.0.len());
    for t in all.0 {
        let Tok::Text(mut s) = t else {
            out.push(t);
            continue;
        };
        if s.is_empty() {
            continue;
        }
        while let Some(c) = s.chars().next() {
            let Some(at) = last_text(&out) else { break };
            let Tok::Text(last) = &mut out[at] else { unreachable!() };
            let p = last.chars().next_back().expect("it is not empty");
            if c == ' ' && (p == ' ' || p == '\u{a0}') {
                s.remove(0);
                continue;
            }
            // The quotation that ends between the two.
            let ended = out[at + 1..].iter().position(|t| *t == Tok::Close).is_some() && inside;
            let quote = ended.then(|| ended_quote(&out, at)).flatten();
            if let Some(end) = quote.filter(|_| ".,!?".contains(c)) {
                s.remove(0);
                match meet(p, c) {
                    Some(m) => {
                        let Tok::Text(last) = &mut out[at] else { unreachable!() };
                        last.pop();
                        last.push_str(&m);
                    }
                    None if end == at + 1 => {
                        let Tok::Text(last) = &mut out[at] else { unreachable!() };
                        last.push(c);
                    }
                    None => out.insert(end, Tok::Text(c.to_string())),
                }
                continue;
            }
            // The space before a sign that has none goes.
            if let Some(m) = meet(p, c) {
                if m.starts_with(c) && "!?".contains(c) && inside {
                    // It can belong within the quotation before it.
                    let Tok::Text(last) = &mut out[at] else { unreachable!() };
                    last.pop();
                    if !last.is_empty() || last_text(&out).is_some() {
                        continue;
                    }
                }
                s.remove(0);
                let Tok::Text(last) = &mut out[at] else { unreachable!() };
                last.pop();
                last.push_str(&m);
                continue;
            }
            break;
        }
        if !s.is_empty() {
            out.push(Tok::Text(s));
        }
    }
    Toks(out)
}

/// The place where a quotation ends after the text at `at`, the innermost one.
fn ended_quote(all: &[Tok], at: usize) -> Option<usize> {
    let mut open = Vec::new();
    for t in &all[..at] {
        match t {
            Tok::Open(w) => open.push(*w),
            Tok::Close => _ = open.pop(),
            Tok::Text(_) => {}
        }
    }
    for (n, t) in all.iter().enumerate().skip(at + 1) {
        match t {
            Tok::Close => {
                if open.pop() == Some(Wrap::Quoted) {
                    return (!open.contains(&Wrap::AsIs)).then_some(n);
                }
            }
            _ => return None,
        }
    }
    None
}
