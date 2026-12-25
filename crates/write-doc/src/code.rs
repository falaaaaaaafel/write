//! What a field is told to do: its name, what it is about, and its switches, such as `\h`. And how numbers look
//! that a field shows.
use crate::{listing::is_filled, model::Props, numbering::number, rich::Rich};

/// The code of a field in its parts. Where the looks of its words matter, these are [`Rich`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Code<T = String> {
    /// In capitals, such as `PAGE`.
    pub name: String,
    /// The words that belong to no switch, such as the name of a bookmark.
    pub args: Vec<T>,
    /// The letter of each switch in lower case, with the word that belongs to it.
    switches: Vec<(char, T)>,
}

/// What a word of a code is kept as.
trait Word: Default {
    fn put(&mut self, letter: char, look: &Props);
    fn text(&self) -> String;
}

impl Word for String {
    fn put(&mut self, letter: char, _: &Props) {
        self.push(letter);
    }
    fn text(&self) -> String {
        self.clone()
    }
}

impl Word for Rich {
    fn put(&mut self, letter: char, look: &Props) {
        self.push(letter, look);
    }
    fn text(&self) -> String {
        Rich::text(self)
    }
}

/// The switches of a field that are followed by a word of their own.
fn takes_word(field: &str, switch: char) -> bool {
    let of = match field {
        "TOC" => "abcdflnopst",
        "SEQ" => "rs",
        "REF" => "d",
        "HYPERLINK" => "lot",
        "INDEX" => "bcdefghklpsz",
        "XE" => "frty",
        "TA" => "clrs",
        "TOA" => "bcdegls",
        "TC" => "fl",
        "CITATION" => "fspvlm",
        _ => "",
    };
    "*#@".contains(switch) || of.contains(switch)
}

impl<T> Code<T> {
    pub fn has(&self, switch: char) -> bool {
        self.switches.iter().any(|s| s.0 == switch)
    }
}

#[expect(private_bounds, reason = "only for the two kinds of words in this module")]
impl<T: Word> Code<T> {
    fn of<'a>(letters: impl Iterator<Item = (char, &'a Props)>) -> Code<T> {
        let mut out = Code { name: String::new(), args: Vec::new(), switches: Vec::new() };
        // The switch that waits for its word.
        let mut waits = false;
        for piece in split::<T>(letters) {
            match piece {
                Piece::Switch(c) => {
                    out.switches.push((c, T::default()));
                    waits = takes_word(&out.name, c);
                }
                Piece::Text(t) if out.name.is_empty() && out.switches.is_empty() => out.name = t.text().to_uppercase(),
                Piece::Text(t) => match out.switches.last_mut().filter(|_| waits) {
                    Some(s) => (s.1, waits) = (t, false),
                    None => out.args.push(t),
                },
            }
        }
        out
    }
}

impl Code<Rich> {
    pub(crate) fn read_rich(code: &Rich) -> Code<Rich> {
        Code::of(code.letters())
    }

    pub(crate) fn after(&self, switch: char) -> Option<&Rich> {
        self.switches.iter().find(|s| s.0 == switch).map(|s| &s.1)
    }
}

impl Code {
    pub fn read(code: &str) -> Code {
        // What follows this name is for the program that wrote it, and can be long.
        if code.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case("ADDIN")) {
            return Code { name: "ADDIN".into(), ..Code::default() };
        }
        let look = Props::default();
        Code::of(code.chars().map(|c| (c, &look)))
    }

    /// The word after a switch. Empty for one that stands alone.
    pub fn after(&self, switch: char) -> Option<&str> {
        self.switches.iter().find(|s| s.0 == switch).map(|s| s.1.as_str())
    }

    /// The same without the backslashes that only say that the sign after them is one like any other.
    pub fn own(&self, switch: char) -> Option<String> {
        let mut letters = self.after(switch)?.chars();
        let next = || letters.next().and_then(|c| if c == '\\' { letters.next() } else { Some(c) });
        Some(std::iter::from_fn(next).collect())
    }

    /// The words after all switches of one kind.
    pub fn all(&self, switch: char) -> impl Iterator<Item = &str> {
        self.switches.iter().filter(move |s| s.0 == switch).map(|s| s.1.as_str())
    }

    /// The first word that belongs to no switch.
    pub fn arg(&self) -> Option<&str> {
        self.args.first().map(String::as_str)
    }

    /// Gives a switch another word, or takes it out.
    pub(crate) fn set(&mut self, switch: char, word: Option<&str>) {
        self.put(|s| s.0 == switch, word.map(|w| (switch, w.to_string())));
    }

    /// Puts a switch in the place of others.
    fn put(&mut self, gone: impl Fn(&(char, String)) -> bool, new: Option<(char, String)>) {
        let at = self.switches.iter().position(&gone).unwrap_or(self.switches.len());
        self.switches.retain(|s| !gone(s));
        self.switches.splice(at..at, new);
    }

    /// Asks for numbers in a format, by its name in files.
    pub(crate) fn set_format(&mut self, format: &str) {
        // What asks for it already stays as it is written.
        if self.format() == Some(format) {
            return;
        }
        let name = FORMATS.iter().find(|f| f.1 == format).map_or("ARABIC", |f| f.0);
        self.put(|s| s.0 == '*' && format_named(&s.1).is_some(), Some(('*', name.into())));
    }

    /// The format of numbers that the field asks for.
    pub fn format(&self) -> Option<&'static str> {
        self.switches.iter().filter(|s| s.0 == '*').find_map(|s| format_named(&s.1))
    }

    /// How the field shows a number that would be in the format `usual` otherwise.
    pub fn number(&self, n: i32, usual: &str) -> String {
        let shown = match (self.after('#'), self.format()) {
            (Some(p), _) => picture(n, p),
            (None, Some("dollarText")) => format!("{} and 00/100", in_words(n, "cardinalText")),
            (None, f) => in_words(n, f.unwrap_or(usual)),
        };
        self.cased(shown)
    }

    /// Text with the capitals that the switches ask for.
    pub fn cased(&self, mut text: String) -> String {
        for (_, how) in self.switches.iter().filter(|s| s.0 == '*') {
            text = match how.to_ascii_lowercase().as_str() {
                "upper" => text.to_uppercase(),
                "lower" => text.to_lowercase(),
                "firstcap" => first_big(&text),
                "caps" => text.split_inclusive(char::is_whitespace).map(first_big).collect(),
                _ => continue,
            };
        }
        text
    }
}

impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        // Word does not mind quotes that nothing needs, and has them around most words itself.
        let sign = |c: char| !c.is_alphanumeric() && c != '_';
        let plain = |w: &str| w.contains(|c| !sign(c)) && !w.contains(|c| sign(c) && c != '.' && c != '-');
        let quoted = |w: &str| match !plain(w) || is_filled(&self.name) || self.name == "HYPERLINK" {
            true => {
                let letters = w.chars().flat_map(|c| needs_backslash(c).then_some('\\').into_iter().chain([c]));
                format!("\"{}\"", letters.collect::<String>())
            }
            false => w.to_string(),
        };
        write!(f, "{}", self.name)?;
        self.args.iter().try_for_each(|a| write!(f, " {}", quoted(a)))?;
        for (switch, word) in &self.switches {
            write!(f, " \\{switch}")?;
            if !word.is_empty() {
                write!(f, " {}", quoted(word))?;
            }
        }
        Ok(())
    }
}

/// Formats of numbers as Word calls them in the codes that it writes, and by their names in files.
const FORMATS: [(&str, &str); 11] = [
    ("ARABIC", "decimal"),
    ("alphabetic", "lowerLetter"),
    ("ALPHABETIC", "upperLetter"),
    ("roman", "lowerRoman"),
    ("ROMAN", "upperRoman"),
    ("Ordinal", "ordinal"),
    ("CardText", "cardinalText"),
    ("OrdText", "ordinalText"),
    ("DollarText", "dollarText"),
    ("Hex", "hex"),
    ("ArabicDash", "numberInDash"),
];

/// Numbers in words have small letters in fields, unlike in lists (HD-11).
fn in_words(n: i32, format: &str) -> String {
    match format {
        "cardinalText" | "ordinalText" => number(n, format).to_lowercase(),
        _ => number(n, format),
    }
}

fn first_big(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// The format of numbers that goes by a name in `\*`. Capitals only matter for letters and roman numbers.
fn format_named(name: &str) -> Option<&'static str> {
    let big = name.starts_with(char::is_uppercase);
    Some(match name.to_ascii_lowercase().as_str() {
        "arabic" => "decimal",
        "roman" if big => "upperRoman",
        "roman" => "lowerRoman",
        "alphabetic" if big => "upperLetter",
        "alphabetic" => "lowerLetter",
        "ordinal" => "ordinal",
        "cardtext" => "cardinalText",
        "ordtext" => "ordinalText",
        "dollartext" => "dollarText",
        "hex" => "hex",
        "arabicdash" => "numberInDash",
        _ => return None,
    })
}

/// A number the way the picture after `\#` draws it, such as `#,##0.00`.
fn picture(n: i32, picture: &str) -> String {
    // Parts for numbers above and below zero, and for zero.
    let parts: Vec<&str> = split_outside(picture, ';');
    let part = match (n.signum(), parts.as_slice()) {
        (-1, [_, below, ..]) => below,
        (0, [.., zero]) if parts.len() > 2 => zero,
        _ => parts[0],
    };
    let mut digits: Vec<char> = n.unsigned_abs().to_string().chars().collect();
    if digits == ['0'] {
        digits.clear();
    }
    let whole = split_outside(part, '.')[0].len();
    let places: Vec<(usize, char)> = outside_quotes(part).filter(|(_, c)| "0#x".contains(*c)).collect();
    let mut left = places.iter().filter(|(i, _)| *i < whole).count();
    let (mut out, mut begun, mut quoted) = (String::new(), false, false);
    if n < 0 && parts.len() < 2 && !part.contains('-') {
        out.push('-');
    }
    for (i, c) in part.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            _ if quoted => out.push(c),
            '0' | '#' | 'x' if i < whole => {
                // The first place takes all digits that have none of their own.
                let more = if begun { 0 } else { digits.len().saturating_sub(left) };
                let grouped = part[..whole].contains(',');
                for at in (left..left + more).rev() {
                    out.push(digits[digits.len() - 1 - at]);
                    out.extend((grouped && at % 3 == 0).then_some(','));
                }
                left -= 1;
                begun |= more > 0;
                match digits.len().checked_sub(left + 1) {
                    Some(d) => {
                        out.push(digits[d]);
                        begun = true;
                    }
                    None if c == '0' || begun => {
                        out.push('0');
                        begun = true;
                    }
                    None => out.push(' '),
                }
            }
            '0' => out.push('0'),
            '#' | 'x' => out.push(' '),
            ',' if i < whole => out.extend(begun.then_some(',')),
            _ => out.push(c),
        }
    }
    out
}

/// The characters that do not stand between single quotes.
fn outside_quotes(s: &str) -> impl Iterator<Item = (usize, char)> {
    s.char_indices()
        .scan(false, |quoted, (i, c)| {
            *quoted ^= c == '\'';
            Some((!*quoted && c != '\'').then_some((i, c)))
        })
        .flatten()
}

fn split_outside(s: &str, by: char) -> Vec<&str> {
    let mut from = 0;
    let mut out = Vec::new();
    for (i, _) in outside_quotes(s).filter(|(_, c)| *c == by) {
        out.push(&s[from..i]);
        from = i + by.len_utf8();
    }
    out.push(&s[from..]);
    out
}

/// Whether words can stand between two of these. Word takes the curly ones for that as well.
fn is_quote(c: char) -> bool {
    matches!(c, '"' | '“' | '”')
}

/// Whether a backslash has to stand before a letter that is one of a word between quotes.
pub(crate) fn needs_backslash(c: char) -> bool {
    is_quote(c) || c == '\\'
}

enum Piece<T> {
    Switch(char),
    Text(T),
}

/// The words of a code, with those between quotes as one.
fn split<'a, T: Word>(letters: impl Iterator<Item = (char, &'a Props)>) -> Vec<Piece<T>> {
    let (mut out, mut word, mut quoted) = (Vec::new(), None::<T>, false);
    let mut letters = letters.peekable();
    while let Some((c, look)) = letters.next() {
        match c {
            c if is_quote(c) => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            // A backslash keeps its meaning for a quote or another one, and begins a switch otherwise.
            '\\' if letters.peek().is_some_and(|(c, _)| needs_backslash(*c)) => {
                let word = word.get_or_insert_default();
                letters.next().into_iter().for_each(|(c, look)| word.put(c, look));
            }
            '\\' if !quoted => {
                out.extend(word.take().map(Piece::Text));
                out.extend(letters.next().map(|(c, _)| Piece::Switch(c.to_ascii_lowercase())));
            }
            c if c.is_whitespace() && !quoted => out.extend(word.take().map(Piece::Text)),
            // A sum needs no blank after its sign.
            '=' if out.is_empty() && word.is_none() => {
                let mut sign = T::default();
                sign.put(c, look);
                out.push(Piece::Text(sign));
            }
            c => word.get_or_insert_default().put(c, look),
        }
    }
    out.extend(word.map(Piece::Text));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_has_a_name_words_and_switches() {
        let c = Code::read(" hyperlink \"a b\" \\o \"\" \\l\"x\\\"y\"");
        assert_eq!((c.name.as_str(), c.args.as_slice()), ("HYPERLINK", ["a b".to_string()].as_slice()));
        assert_eq!((c.after('o'), c.after('l'), c.after('m')), (Some(""), Some("x\"y"), None));
        assert_eq!(Code::read(r#"HYPERLINK "C:\\a""#).arg(), Some(r"C:\a"));
        assert_eq!(Code::read(r#"XE "The \“Raven\”""#).arg(), Some("The “Raven”"));
        // The word after some switches is about the field, and after others about the switch.
        let c = Code::read("REF \\h _Ref1 \\* MERGEFORMAT");
        assert_eq!((c.arg(), c.after('h'), c.after('*')), (Some("_Ref1"), Some(""), Some("MERGEFORMAT")));
        let c = Code::read("TOC \\o\"1-3\"\\h\\z \\t “My Style,2”");
        assert_eq!(
            (c.after('o'), c.has('h'), c.after('z'), c.after('t')),
            (Some("1-3"), true, Some(""), Some("My Style,2"))
        );
        let c = Code::read("SEQ Figure \\r0 \\h");
        assert_eq!((c.arg(), c.after('r'), c.has('h')), (Some("Figure"), Some("0"), true));
        assert_eq!(Code::read("=2 + 2").args, ["2", "+", "2"]);
        assert_eq!(Code::read("  "), Code::default());
        for code in [
            "TOC \\o \"1-3\" \\h \\t \"My Style,2\"",
            "HYPERLINK \"C:\\\\a \\\"b\\\"\" \\l \"x\"",
            "SEQ Figure \\r 0 \\h",
            "SEQ Abb. \\* ARABIC",
            "REF a \\d \"-\"",
            "SEQ \"a b\"",
            "TOC \\t \"\\“My\\” Style,2\"",
        ] {
            assert_eq!(Code::read(code).to_string(), code);
        }
    }

    /// What Word printed for these (docx.js, `word-seq`, `word-page-fields` and `word-stops-fields`).
    #[test]
    fn numbers_look_as_the_switches_say() {
        let is = |n: i32, switches: &str, shown: &str| {
            assert_eq!(Code::read(&format!("SEQ a {switches}")).number(n, "decimal"), shown, "{n} {switches}");
        };
        is(4, "", "4");
        for (name, shown) in [
            ("ARABIC", "4"),
            ("Arabic", "4"),
            ("arabic", "4"),
            ("ROMAN", "IV"),
            ("roman", "iv"),
            ("Roman", "IV"),
            ("ALPHABETIC", "D"),
            ("alphabetic", "d"),
            ("Alphabetic", "D"),
            ("Ordinal", "4th"),
            ("CardText", "four"),
            ("OrdText", "fourth"),
            ("Hex", "4"),
            ("DollarText", "four and 00/100"),
            ("ArabicDash", "- 4 -"),
            ("Upper", "4"),
            ("roman \\* Upper", "IV"),
            ("ALPHABETIC \\* Lower", "d"),
            ("Ordinal \\* Upper", "4TH"),
            ("Ordinal \\* FirstCap", "4th"),
            ("CardText \\* FirstCap", "Four"),
            ("Arabic \\* MERGEFORMAT", "4"),
        ] {
            is(4, &format!("\\* {name}"), shown);
        }
        is(0, "\\* ROMAN", "");
        is(27, "\\* ALPHABETIC", "AA");
        is(1994, "\\* ROMAN", "MCMXCIV");
        for (n, picture, shown) in [
            (4, "00", "04"),
            (5, "000", "005"),
            (5, "0", "5"),
            (5, "#", "5"),
            (1234, "#,##0", "1,234"),
            (1234, "00", "1234"),
            (1, "0.00", "1.00"),
            (1, "#,##0", "   1"),
            (1, "x##", "  1"),
            (1, "'p'00", "p01"),
        ] {
            is(n, &format!("\\# \"{picture}\""), shown);
        }
        is(1234567, "\\# \"#,##0\"", "1,234,567");
        is(-5, "\\# 0;(0)", "(5)");
        is(-5, "\\# 00", "-05");
        is(0, "\\# 0;0;none", "none");
    }
}
