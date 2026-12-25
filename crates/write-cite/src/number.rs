//! Numbers of volumes, editions and pages.

/// A part of a field with numbers: what is in front, the number, what is behind, and what divides it from the next.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Piece {
    pub before: String,
    pub number: String,
    pub after: String,
    pub by: String,
}

const DASHES: [char; 4] = ['-', '–', '—', '‑'];

/// Reads a field that has only numbers, such as `2`, `2nd`, `D2`, `2, 3` or `2-4`.
pub(crate) fn numeric(s: &str) -> Option<Vec<Piece>> {
    let mut out: Vec<Piece> = Vec::new();
    let mut rest = s.trim();
    if rest.is_empty() {
        return None;
    }
    loop {
        let end = rest.find(|c: char| c.is_whitespace() || c == ',' || c == '&' || DASHES.contains(&c));
        let (word, more) = rest.split_at(end.unwrap_or(rest.len()));
        let from = word.find(|c: char| c.is_ascii_digit())?;
        let to = word[from..].find(|c: char| !c.is_ascii_digit()).map_or(word.len(), |n| from + n);
        let (before, after) = (&word[..from], &word[to..]);
        if !before.chars().chain(after.chars()).all(|c| c.is_alphanumeric() || "'’.".contains(c)) || after.contains(' ')
        {
            return None;
        }
        let more = more.trim_start();
        let mut piece =
            Piece { before: before.into(), number: word[from..to].into(), after: after.into(), by: String::new() };
        let Some(c) = more.chars().next() else {
            out.push(piece);
            return Some(out);
        };
        if !(c == ',' || c == '&' || DASHES.contains(&c)) {
            return None;
        }
        piece.by = c.to_string();
        out.push(piece);
        rest = more[c.len_utf8()..].trim_start();
        if rest.is_empty() {
            return None;
        }
    }
}

pub(crate) fn is_numeric(s: &str) -> bool {
    numeric(s).is_some()
}

/// Whether a word for what is in this field has to be in the plural.
pub(crate) fn is_many(variable: &str, s: &str) -> bool {
    if matches!(variable, "number-of-pages" | "number-of-volumes") {
        return s.trim().parse::<u64>().is_ok_and(|n| n > 1);
    }
    let s = s.replace("\\-", "");
    if numeric(&s).is_some_and(|p| p.len() > 1) {
        return true;
    }
    // Pages can have more around them, such as "12 n. 3" or "xi-xx".
    let parts: Vec<&str> = s.split(['-', '–', '—', ',', '&', ';']).map(str::trim).collect();
    let page = |p: &&str| {
        let roman = !p.is_empty() && p.chars().all(|c| "ivxlcdm".contains(c.to_ascii_lowercase()));
        roman || p.contains(|c: char| c.is_ascii_digit())
    };
    if parts.len() > 1 {
        return parts.iter().filter(|p| page(p)).count() > 1;
    }
    s.split_whitespace().any(|w| matches!(w, "and" | "et" | "und" | "ff" | "ff."))
        && s.contains(|c: char| c.is_ascii_digit())
}

pub(crate) fn roman(n: u64) -> Option<String> {
    const SIGNS: [(u64, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    if !(1..5000).contains(&n) {
        return None;
    }
    let mut left = n;
    let mut out = String::new();
    for (value, sign) in SIGNS {
        while left >= value {
            out.push_str(sign);
            left -= value;
        }
    }
    Some(out)
}

/// A page as what is in front of its number and the number.
fn page(s: &str) -> Option<(&str, &str)> {
    let at = s.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |n| n + s[n..].chars().next().map_or(1, char::len_utf8));
    (at < s.len()).then(|| s.split_at(at))
}

/// Shortens or lengthens the ranges in a field with pages, and puts the dash of the language in them.
pub(crate) fn pages(s: &str, format: Option<&str>, dash: &str) -> String {
    const KEPT: &str = "\u{1}";
    let s = s.replace("\\-", KEPT).replace("--", "-");
    let mut out = String::new();
    let mut rest = s.as_str();
    loop {
        let end = rest.find([',', '&', ';']);
        let (part, more) = rest.split_at(end.unwrap_or(rest.len()));
        let lead = &part[..part.len() - part.trim_start().len()];
        let tail = &part[part.trim_end().len()..];
        out.push_str(lead);
        out.push_str(&range(part.trim(), format, dash));
        out.push_str(tail);
        let Some(c) = more.chars().next() else { break };
        out.push(c);
        rest = &more[c.len_utf8()..];
    }
    out.replace(KEPT, "-")
}

fn range(s: &str, format: Option<&str>, dash: &str) -> String {
    let ends: Vec<&str> = s.split(DASHES).map(str::trim).collect();
    let [a, b] = ends[..] else { return s.to_string() };
    if a.is_empty() || b.is_empty() || a.contains(' ') || b.contains(' ') {
        return s.to_string();
    }
    let roman = |s: &str| s.chars().all(|c| "ivxlcdm".contains(c.to_ascii_lowercase()));
    let plain = || format!("{a}{dash}{b}");
    let (Some((lead, from)), Some((also, to))) = (page(a), page(b)) else {
        return if roman(a) && roman(b) { plain() } else { s.to_string() };
    };
    let Some(format) = format else { return plain() };
    if also != lead || from.len() > 18 || to.len() > 18 {
        return format!("{a}-{b}");
    }
    // The whole of the second number, when it leaves out what is the same.
    let full = if to.len() < from.len() { format!("{}{to}", &from[..from.len() - to.len()]) } else { to.to_string() };
    let (Ok(x), Ok(y)) = (from.parse::<u64>(), full.parse::<u64>()) else { return plain() };
    if y <= x || full.len() != from.len() {
        return if y < x { format!("{a}-{b}") } else { format!("{a}{dash}{lead}{full}") };
    }
    let same = from.bytes().zip(full.bytes()).take_while(|(p, q)| p == q).count();
    let least = |keep: usize| full[same.min(full.len().saturating_sub(keep))..].to_string();
    let short = match format {
        "minimal" => least(1),
        "minimal-two" => least(2),
        "chicago" | "chicago-15" | "chicago-16" => {
            let changed = full.len() - same;
            if x < 100 || x % 100 == 0 {
                full.clone()
            } else if x % 100 < 10 {
                least(1)
            } else if from.len() == 4 && changed >= 3 && format != "chicago-16" {
                full.clone()
            } else {
                least(2)
            }
        }
        _ => return format!("{a}{dash}{lead}{full}"),
    };
    let lead = if short == full { lead } else { "" };
    format!("{a}{dash}{lead}{short}")
}
