//! The order of sources.
use crate::date::day_key;
use crate::item::{DATES, NAMES, NUMBERS};
use crate::style::{El, Locale};
use crate::tok::rich;
use crate::writer::{Job, Writer};
use icu_collator::options::{CollatorOptions, Strength};
use icu_collator::{Collator, CollatorBorrowed};
use std::cmp::Ordering;

pub(crate) struct Order {
    collator: Option<CollatorBorrowed<'static>>,
}

impl Order {
    pub fn new(locale: &Locale) -> Order {
        let mut options = CollatorOptions::default();
        options.strength = Some(Strength::Secondary);
        let wanted = locale.language.parse::<icu_locale_core::Locale>().unwrap_or(icu_locale_core::Locale::UNKNOWN);
        Order { collator: Collator::try_new((&wanted).into(), options).ok() }
    }

    /// Compares two texts, of which each line is a part that counts by itself. Signs do not count.
    fn text(&self, a: &str, b: &str) -> Ordering {
        let bare = |s: &str| {
            let s = s.replace(|c: char| "\"“”‘«»„‚‹›()[]{},.:;".contains(c), "");
            s.trim_start_matches(['\'', '’', ' ']).to_string()
        };
        let (mut a, mut b) = (a.split('\n').map(bare), b.split('\n').map(bare));
        loop {
            let (a, b) = match (a.next(), b.next()) {
                (None, None) => return Ordering::Equal,
                (None, _) => return Ordering::Less,
                (_, None) => return Ordering::Greater,
                (Some(a), Some(b)) => (a, b),
            };
            let o = match &self.collator {
                Some(c) => c.compare(&a, &b),
                None => a.to_lowercase().cmp(&b.to_lowercase()),
            };
            if o != Ordering::Equal {
                return o;
            }
        }
    }

    /// Compares what the keys of two sources say. What has nothing comes last.
    pub fn compare(&self, a: &[String], b: &[String], keys: &[&El]) -> Ordering {
        for ((a, b), key) in a.iter().zip(b).zip(keys) {
            let o = match (a.is_empty(), b.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => return Ordering::Greater,
                (false, true) => return Ordering::Less,
                _ => self.text(a, b),
            };
            let o = if key.get("sort") == Some("descending") { o.reverse() } else { o };
            if o != Ordering::Equal {
                return o;
            }
        }
        Ordering::Equal
    }
}

/// What the keys of a section say about a source.
pub(crate) fn keys<'a>(job: Job<'a>, section: &'a El) -> Vec<String> {
    let Some(sort) = section.kid("sort") else { return Vec::new() };
    sort.all("key").map(|k| key(Job { key: Some(k), ..job }, section, k)).collect()
}

fn key<'a>(job: Job<'a>, section: &'a El, key: &'a El) -> String {
    let mut w = Writer::new(job, section);
    let Some(name) = key.get("variable") else { return w.key(key).plain() };
    if NAMES.contains(&name) {
        return w.name_key(name);
    }
    if DATES.contains(&name) {
        return job
            .item
            .date(name)
            .map_or(String::new(), |d| d.said.clone().unwrap_or_else(|| day_key(&d, true, true)));
    }
    let said = w.field(name).unwrap_or_default();
    if NUMBERS.contains(&name) {
        return crate::number::numeric(&said).map_or(said, |p| format!("{:0>12}", p[0].number));
    }
    rich(&said).plain()
}
