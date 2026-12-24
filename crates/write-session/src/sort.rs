//! Putting paragraphs and the rows of tables in order.
use crate::{Error, Session};
use icu_collator::{Collator, CollatorPreferences, options::CollatorOptions, options::Strength};
use icu_locale_core::Locale;
use std::{cmp::Ordering, collections::HashSet, sync::Arc};
use write_doc::{
    Pos, Selection,
    format::Merge,
    model::*,
    table::{Grid, GridRow, Parts, Reach},
};

/// What the text that decides is read as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortAs {
    #[default]
    Text,
    Number,
    Date,
}

/// One of the things that decide. The next one counts where this one says that two are the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SortKey {
    /// The column of a table, or of paragraphs with a sign between their columns. `None` stands for all.
    pub column: Option<usize>,
    pub kind: SortAs,
    /// From the end of the alphabet to its beginning, or from the largest number to the smallest.
    pub down: bool,
}

/// How to put something in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Sort {
    pub keys: Vec<SortKey>,
    /// The first one only says what the others are, and stays where it is.
    pub header: bool,
    /// Whether small letters come before the same ones as capitals.
    pub exact_case: bool,
    /// The sign between the columns of a paragraph.
    pub between: char,
}

impl Default for Sort {
    fn default() -> Self {
        Sort { keys: vec![SortKey::default()], header: false, exact_case: false, between: '\t' }
    }
}

/// What there is to put in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sortable {
    /// Rows of a table, and not paragraphs.
    pub table: bool,
    pub count: usize,
    /// What the first of them says in each of its columns.
    pub names: Vec<String>,
    /// What the others seem to have in each column.
    pub kinds: Vec<SortAs>,
    /// Whether the first one is likely to be about the others.
    pub header: bool,
    /// Whether it stays on top without being asked, as rows do that come back on every page.
    pub fixed: bool,
}

/// Something that moves as one.
struct Item {
    ids: Vec<NodeId>,
    columns: Vec<String>,
    /// The language that it is in.
    lang: String,
}

struct Items {
    table: bool,
    header: bool,
    fixed: bool,
    all: Vec<Item>,
}

/// What a text is worth among others. What cannot be read as asked for comes first.
#[derive(Clone, Debug, PartialEq, PartialOrd)]
enum Worth {
    Nothing,
    Number(f64),
    Day([i64; 4]),
    Text(String),
}

/// Languages that write a point before the parts of a number. Most others have a comma there.
const POINT: [&str; 21] = [
    "en", "zh", "ja", "ko", "th", "he", "iw", "hi", "bn", "ta", "te", "mr", "gu", "pa", "ur", "ms", "sw", "ga", "mt",
    "cy", "fil",
];

/// How months begin in a number of languages.
const MONTHS: [&[&str]; 12] = [
    &["jan", "ene", "gen"],
    &["feb", "fev", "fév"],
    &["mar", "mrt", "mär", "maa"],
    &["apr", "abr", "avr"],
    &["may", "mei", "mai", "mag"],
    &["jun", "juin", "giu"],
    &["jul", "juil", "lug"],
    &["aug", "agu", "agt", "ags", "ago", "aoû"],
    &["sep", "set"],
    &["oct", "okt", "out", "ott"],
    &["nov"],
    &["dec", "des", "dez", "dic", "déc"],
];

/// The first number in a text.
fn number(text: &str, lang: &str) -> Option<f64> {
    let point = POINT.contains(&lang.split('-').next().unwrap_or_default());
    let from = text.find(|c: char| c.is_ascii_digit())?;
    // Accounts put what is owed in brackets.
    let minus = text[..from].trim_end().ends_with(['-', '−', '–', '(']);
    let mut digits: Vec<char> = text[from..].chars().collect();
    let three = |i: usize| {
        let after = digits[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        after == 3
    };
    // Signs between digits belong to the number. Spaces only stand between thousands.
    let ends = |i: &usize| match digits[*i] {
        c if c.is_ascii_digit() => false,
        '.' | ',' => !digits.get(i + 1).is_some_and(char::is_ascii_digit),
        ' ' | '\u{a0}' | '\u{202f}' | '\'' | '’' => !three(*i),
        _ => true,
    };
    let end = (0..digits.len()).find(ends).unwrap_or(digits.len());
    digits.truncate(end);
    let signs: Vec<(usize, char)> = digits.iter().copied().enumerate().filter(|(_, c)| ".,".contains(*c)).collect();
    let parts = match signs.last() {
        // Of two different signs, the last one is before the parts.
        Some((at, c)) if signs.iter().any(|s| s.1 != *c) => Some(*at),
        Some((at, c)) if signs.len() == 1 => {
            let thousands = digits.len() - at == 4 && (*c == ',') == point;
            (!thousands).then_some(*at)
        }
        _ => None,
    };
    let clean = digits.iter().enumerate().filter_map(|(i, c)| match c {
        _ if Some(i) == parts => Some('.'),
        c => c.is_ascii_digit().then_some(*c),
    });
    let n: f64 = clean.collect::<String>().parse().ok()?;
    Some(if minus { -n } else { n })
}

/// The day in a text as year, month and day, and the seconds of it that had passed.
fn day(text: &str, lang: &str) -> Option<[i64; 4]> {
    let (mut numbers, mut month, mut clock) = (Vec::new(), None, 0);
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let kind = |c: char| (c.is_ascii_digit(), c.is_alphabetic());
        let end = rest.find(|o: char| kind(o) != kind(c)).unwrap_or(rest.len());
        let (part, after) = rest.split_at(end);
        rest = after;
        if c.is_ascii_digit() {
            let mut n: i64 = part.parse().ok()?;
            // Hours, minutes and seconds.
            if numbers.len() >= 2 || (month.is_some() && !numbers.is_empty()) {
                let mut times = Vec::new();
                while let Some(more) = rest.strip_prefix([':']) {
                    let end = more.find(|c: char| !c.is_ascii_digit()).unwrap_or(more.len());
                    times.push(more[..end].parse::<i64>().ok()?);
                    rest = &more[end..];
                }
                if let Some(minutes) = times.first() {
                    let word = rest.trim_start().to_lowercase();
                    let noon = i64::from(word.starts_with("pm")) - i64::from(word.starts_with("am"));
                    n = if noon == 0 { n } else { n % 12 + 6 * (noon + 1) };
                    clock = n * 3600 + minutes * 60 + times.get(1).unwrap_or(&0);
                    continue;
                }
            }
            numbers.push((n, part.len()));
        } else if c.is_alphabetic() && month.is_none() {
            let word = part.to_lowercase();
            month = MONTHS.iter().position(|m| m.iter().any(|m| word.starts_with(m))).map(|m| m as i64 + 1);
        }
    }
    let full = |(n, digits): (i64, usize)| match n {
        _ if digits > 2 => n,
        0..50 => n + 2000,
        _ => n + 1900,
    };
    let year = |n: (i64, usize)| n.1 > 2 || n.0 > 31;
    let (y, m, d) = match (month, numbers.as_slice()) {
        (Some(m), [y]) if year(*y) => (full(*y), m, 0),
        (Some(m), [d]) => (0, m, d.0),
        (Some(m), [y, d, ..]) if year(*y) => (full(*y), m, d.0),
        (Some(m), [d, y, ..]) => (full(*y), m, d.0),
        (None, [y, m, d, ..]) if year(*y) => (full(*y), m.0, d.0),
        (None, [a, b, y, ..]) => {
            // Only the United States and a few others begin with the month.
            let us = matches!(lang, "en" | "en-US" | "en-PH" | "es-US");
            let (d, m) = if (us || b.0 > 12) && a.0 <= 12 { (b.0, a.0) } else { (a.0, b.0) };
            (full(*y), m, d)
        }
        (None, [m, y]) if year(*y) => (full(*y), m.0, 0),
        (None, [y, m]) if year(*y) => (full(*y), m.0, 0),
        (None, [y]) if y.1 == 4 => (y.0, 0, 0),
        _ => return None,
    };
    ((0..=12).contains(&m) && d <= 31).then_some([y, m, d, clock])
}

/// What a column has, by what most people would take it for.
fn kind_of<'a>(texts: impl Iterator<Item = (&'a str, &'a str)>) -> SortAs {
    let texts: Vec<_> = texts.map(|(t, lang)| (t.trim(), lang)).filter(|t| !t.0.is_empty()).collect();
    let all = |f: fn(&str, &str) -> bool| !texts.is_empty() && texts.iter().all(|(t, lang)| f(t, lang));
    // A few letters can be a currency or a measure.
    let number =
        |t: &str, lang: &str| t.chars().filter(|c| c.is_alphabetic()).count() <= 3 && number(t, lang).is_some();
    if all(|t, lang| day(t, lang).is_some_and(|d| d[0] >= 1000 && d[1] > 0)) {
        SortAs::Date
    } else if all(number) {
        SortAs::Number
    } else {
        SortAs::Text
    }
}

impl Item {
    fn worth(&self, key: &SortKey) -> Worth {
        let all;
        let text = match key.column {
            Some(c) => self.columns.get(c).map_or("", |t| t),
            None => {
                all = self.columns.join(" ");
                &all
            }
        };
        let text = text.trim();
        let read = match key.kind {
            _ if text.is_empty() => None,
            SortAs::Text => Some(Worth::Text(text.into())),
            SortAs::Number => number(text, &self.lang).map(Worth::Number),
            SortAs::Date => day(text, &self.lang).map(Worth::Day),
        };
        read.unwrap_or(Worth::Nothing)
    }
}

/// The same things in the order that was asked for.
fn put_in_order(items: Items, how: &Sort) -> Result<Vec<Item>, Error> {
    let (header, mut items) = (how.header || items.fixed, items.all);
    let header = (header && !items.is_empty()).then(|| items.remove(0));
    let mut options = CollatorOptions::default();
    options.strength = Some(if how.exact_case { Strength::Tertiary } else { Strength::Secondary });
    let lang = items.first().map(|i| i.lang.clone()).unwrap_or_default();
    let wish = Locale::try_from_str(&lang).map(CollatorPreferences::from).unwrap_or_default();
    let words = Collator::try_new(wish, options)
        .or_else(|_| Collator::try_new(CollatorPreferences::default(), options))
        .map_err(|_| Error::Broken(String::new()))?;
    let compare = |a: &Worth, b: &Worth| match (a, b) {
        (Worth::Text(a), Worth::Text(b)) => words.compare(a, b),
        _ => a.partial_cmp(b).unwrap_or(Ordering::Equal),
    };
    let worths = |i: &Item| how.keys.iter().map(|k| i.worth(k)).collect::<Vec<_>>();
    let mut all: Vec<(Vec<Worth>, Item)> = items.into_iter().map(|i| (worths(&i), i)).collect();
    all.sort_by(|(a, _), (b, _)| {
        let each = a.iter().zip(b).zip(&how.keys).map(|((a, b), key)| {
            let order = compare(a, b);
            if key.down { order.reverse() } else { order }
        });
        each.fold(Ordering::Equal, Ordering::then)
    });
    Ok(header.into_iter().chain(all.into_iter().map(|(_, i)| i)).collect())
}

impl Session {
    /// The language that most of a paragraph begins with.
    fn lang_of(&self, p: &Arc<Para>) -> String {
        let part = self.part(p, 0..p.len());
        let props = part.runs().next().map_or_else(|| p.mark().clone(), |r| r.props.clone());
        self.layout().formats.run(&part.style, part.cell.as_deref(), &props).lang.to_string()
    }

    /// The rows that are selected, or all of the table that the caret is in.
    fn rows_to_sort(&self) -> Result<Option<Items>, Error> {
        let snap = self.snapshot();
        let Some(range) = self.cells() else { return Ok(None) };
        let Some(table) = snap.table(range.table) else { return Ok(None) };
        let grid = Grid::of(table);
        let several = matches!(snap.reach(self.selection()), Some(Reach::Cells(_))) && range.rows.len() > 1;
        let rows = if several { range.rows } else { 0..grid.rows.len() };
        let formats = &self.layout().formats;
        let on_top = grid.rows.iter().take_while(|r| formats.row(table, r.group).header).count();
        let (first, fixed) = (rows.start, on_top > rows.start);
        let on_top = first.max(on_top);
        let chosen: Vec<_> = grid.rows[on_top..rows.end].iter().filter(|r| !r.gone).collect();
        if chosen.iter().flat_map(|r| &r.cells).any(|c| c.merge != Merge::None) {
            return Err(Error::Merged);
        }
        let item = |r: &GridRow| {
            let mut columns = vec![String::new(); grid.columns];
            for c in &r.cells {
                let text: Vec<String> = c.group.paras().iter().map(|p| p.plain()).collect();
                if let Some(first) = columns.get_mut(c.columns.start) {
                    *first = text.join(" ").trim().into();
                }
            }
            let lang = r.group.paras().first().map(|p| self.lang_of(p)).unwrap_or_default();
            Item { ids: vec![r.group.id], columns, lang }
        };
        // Rows that come back on every page are one thing, which tells what the others are.
        let mut all: Vec<Item> = grid.rows[first..on_top].iter().map(item).collect();
        let ids = all.iter().flat_map(|i| i.ids.clone()).collect();
        all.truncate(1);
        all.iter_mut().for_each(|i| i.ids = Vec::clone(&ids));
        all.extend(chosen.into_iter().map(item));
        let header = first == 0 && Parts::of(table).header;
        Ok(Some(Items { table: true, header: header || fixed, fixed, all }))
    }

    /// The selected paragraphs, or those around the caret up to an empty one or a heading.
    fn paras_to_sort(&self, between: char) -> Items {
        let mut chosen: Vec<Arc<Para>> = self.parts().into_iter().map(|p| p.para).collect();
        let level = |p: &Arc<Para>| self.layout().shown(p.id).and_then(|s| s.format.list).map(|l| l.1);
        if !self.any_selected()
            && let Some(here) = chosen.pop()
        {
            let goes = |p: &Arc<Para>| {
                let head = self.layout().shown(p.id).is_some_and(|s| s.format.outline.is_some());
                !p.plain().trim().is_empty() && !head && level(p).is_some() == level(&here).is_some()
            };
            let flow = self.flow(here.id);
            let at = flow.iter().position(|p| p.id == here.id).unwrap_or(0);
            let reach = |step: &mut dyn Iterator<Item = &Arc<Para>>| {
                let mut last = here.id;
                let together = |p: &&Arc<Para>| {
                    goes(p) && self.beside(last, p.id) && {
                        last = p.id;
                        true
                    }
                };
                step.take_while(together).cloned().collect::<Vec<_>>()
            };
            let mut before = reach(&mut flow[..at].iter().rev());
            before.reverse();
            let after = reach(&mut flow[(at + 1).min(flow.len())..].iter());
            if goes(&here) {
                chosen.extend(before.into_iter().chain([here]).chain(after));
            }
        }
        let same = chosen.windows(2).all(|p| self.beside(p[0].id, p[1].id));
        let mut all: Vec<Item> = Vec::new();
        let top = chosen.first().and_then(level);
        for p in chosen.iter().filter(|_| same) {
            // What is deeper in a list belongs to the item above it.
            if let (Some(top), Some(own), Some(last)) = (top, level(p), all.last_mut())
                && own > top
            {
                last.ids.push(p.id);
                continue;
            }
            let columns = p.plain().split(between).map(|t| t.trim().to_string()).collect();
            all.push(Item { ids: vec![p.id], columns, lang: self.lang_of(p) });
        }
        Items { table: false, header: false, fixed: false, all }
    }

    fn to_sort(&self, between: char) -> Result<Items, Error> {
        // Several paragraphs in one cell are not about the rows, but a few words are no more than a caret.
        let inside = matches!(self.snapshot().reach(self.selection()), Some(Reach::Text(..)));
        let paras = self.paras_to_sort(between);
        if inside && paras.all.len() > 1 {
            return Ok(paras);
        }
        Ok(self.rows_to_sort()?.unwrap_or(paras))
    }

    /// What there is to put in order where the caret is or in the selection, when it is more than one thing.
    pub fn sortable(&self, between: char) -> Result<Sortable, Error> {
        let Items { table, header, fixed, all } = self.to_sort(between)?;
        let (Some(first), true) = (all.first(), all.len() > 1 + usize::from(fixed)) else {
            return Err(Error::NothingToSort);
        };
        let columns = all.iter().map(|i| i.columns.len()).max().unwrap_or(0);
        let mut names = first.columns.clone();
        names.resize(columns, String::new());
        // The first one may only say what the others are.
        let text = |i: &'_ Item, c: usize| (i.columns.get(c).cloned().unwrap_or_default(), i.lang.clone());
        let kinds = (0..columns).map(|c| {
            let texts: Vec<_> = all[1..].iter().map(|i| text(i, c)).collect();
            kind_of(texts.iter().map(|(t, lang)| (t.as_str(), lang.as_str())))
        });
        Ok(Sortable { table, count: all.len(), kinds: kinds.collect(), names, header, fixed })
    }

    /// What there would be from top to bottom, each with its columns.
    pub fn in_order(&self, how: &Sort) -> Result<Vec<Vec<String>>, Error> {
        let items = put_in_order(self.to_sort(how.between)?, how)?;
        Ok(items.into_iter().map(|i| i.columns).collect())
    }

    /// Puts the selected rows or paragraphs in order. With only a caret, those are the ones around it.
    pub fn sort(&mut self, how: &Sort) -> Result<(), Error> {
        let items = self.to_sort(how.between)?;
        let old: Vec<NodeId> = items.all.iter().flat_map(|i| i.ids.clone()).collect();
        let new: Vec<NodeId> = put_in_order(items, how)?.into_iter().flat_map(|i| i.ids).collect();
        if new == old {
            return Ok(());
        }
        // The end of a section is a property of the paragraph before it, and stays where it is.
        let snap = self.snapshot().clone();
        let ends: Vec<Option<String>> =
            old.iter().map(|id| snap.para(*id).and_then(|p| p.props.get("sectPr").map(str::to_string))).collect();
        let moved: HashSet<NodeId> = old.iter().zip(&ends).filter(|(_, e)| e.is_some()).map(|(id, _)| *id).collect();
        let selection = self.in_order_again(&old, &new);
        self.dress_near(|e, after| {
            *after = selection;
            e.arrange(&new)?;
            for (id, end) in new.iter().zip(&ends) {
                if end.is_some() || moved.contains(id) {
                    e.set_prop(*id, "sectPr", end.as_deref())?;
                }
            }
            Ok(())
        })
    }

    /// The selection from the first to the last of what is put in order. A caret or a word in a table stays
    /// where it is.
    fn in_order_again(&self, old: &[NodeId], new: &[NodeId]) -> Selection {
        let (snap, now) = (self.snapshot(), self.selection());
        let ends = |id: &NodeId| -> Option<(Pos, Pos)> {
            let paras = snap.table(*id).map_or_else(|| snap.para(*id).into_iter().collect(), |row| row.paras());
            let (first, last) = (paras.first()?, paras.last()?);
            Some((Pos { para: first.id, at: 0 }, Pos { para: last.id, at: last.len() }))
        };
        let rows = new.first().is_some_and(|id| snap.table(*id).is_some());
        let whole = if rows { matches!(snap.reach(now), Some(Reach::Cells(_))) } else { self.any_selected() };
        let (Some(first), Some(last)) = (new.first().and_then(ends), new.last().and_then(ends)) else { return now };
        // The selection may go on to the start of what comes next.
        let next = snap.ordered(now).map(|o| o.1).filter(|to| !rows && !old.contains(&to.para));
        if whole { Selection { anchor: first.0, head: next.unwrap_or(last.1) } } else { now }
    }
}
