//! What a file says about itself, and the numbers of its pages.
use crate::Source;
use krilla::{
    metadata::{DateTime, Metadata},
    page::{NumberingStyle, PageLabel},
};
use std::{num::NonZeroU32, ops::Range, time::SystemTime};
use write_doc::{model::Props, xml::parse_part};
use write_layout::Layout;

pub fn metadata(source: &Source) -> Metadata {
    let core = (source.file)("docProps/core.xml").and_then(|b| parse_part(&b).ok()).map(|p| p.root);
    let get = |name: &str| {
        let e = core.as_ref()?.els().find(|e| e.name.rsplit(':').next() == Some(name))?;
        Some(e.text().trim().to_string()).filter(|t| !t.is_empty())
    };
    let parts = |t: String, at: &[char]| -> Vec<String> {
        t.split(at).map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect()
    };
    let name = source.name.rsplit_once('.').map_or(source.name, |n| n.0);
    let mut out = Metadata::new()
        .title(get("title").unwrap_or_else(|| name.into()))
        .creator("Write".into())
        .language(language(source))
        .creation_date(date(source.time));
    if let Some(t) = get("creator") {
        out = out.authors(parts(t, &[';']));
    }
    if let Some(t) = get("subject") {
        out = out.description(t);
    }
    if let Some(t) = get("keywords") {
        out = out.keywords(parts(t, &[',', ';']));
    }
    out
}

/// The language that most of the text is in, as far as its styles say.
pub fn language(source: &Source) -> String {
    let formats = &source.layout.formats;
    language_tag(&formats.run(formats.default_style(), None, &Props::default()).lang).to_string()
}

/// The part of the name of a language that all programs know. Word has names such as `es-ES_tradnl`.
pub fn language_tag(name: &str) -> &str {
    let end = name.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(name.len());
    name[..end].trim_end_matches('-')
}

fn date(time: SystemTime) -> DateTime {
    let seconds = time.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (y, m, d) = day(seconds / 86_400);
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    let time = DateTime::new(y).month(m).day(d).hour(hour as u8).minute(minute as u8).second(second as u8);
    time.utc_offset_hour(0).utc_offset_minute(0)
}

/// The year, month and day that is some days after the first of 1970.
fn day(mut days: u64) -> (u16, u8, u8) {
    let leap = |y: u64| y.is_multiple_of(4) && !y.is_multiple_of(100) || y.is_multiple_of(400);
    let mut year = 1970;
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let mut month = 0;
    for length in [31, 28 + u64::from(leap(year)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        month += 1;
        if days < length {
            break;
        }
        days -= length;
    }
    (year as u16, month, days as u8 + 1)
}

/// What to call each of these pages, unless they are simply counted from 1.
pub fn labels(layout: &Layout, pages: Range<usize>) -> Vec<Option<PageLabel>> {
    let of = |n: usize| {
        let page = &layout.pages[n];
        let style = match &*layout.sections[page.section].number_format {
            "decimal" => Some(NumberingStyle::Arabic),
            "lowerRoman" => Some(NumberingStyle::LowerRoman),
            "upperRoman" => Some(NumberingStyle::UpperRoman),
            "lowerLetter" => Some(NumberingStyle::LowerAlpha),
            "upperLetter" => Some(NumberingStyle::UpperAlpha),
            _ => None,
        };
        let number = u32::try_from(page.number).ok().and_then(NonZeroU32::new);
        match style.filter(|_| number.is_some()) {
            Some(style) => (style == NumberingStyle::Arabic, PageLabel::new(Some(style), None, number)),
            None => (false, PageLabel::new(None, Some(page.label.clone()), None)),
        }
    };
    let simple = pages.clone().enumerate().all(|(i, n)| of(n).0 && layout.pages[n].number as usize == i + 1);
    pages.map(|n| (!simple).then(|| of(n).1)).collect()
}

#[cfg(test)]
mod tests {
    use super::day;

    #[test]
    fn days() {
        assert_eq!(day(0), (1970, 1, 1));
        assert_eq!(day(11_016), (2000, 2, 29));
        assert_eq!(day(11_017), (2000, 3, 1));
        assert_eq!(day(20_454), (2026, 1, 1));
        assert_eq!(day(20_818), (2026, 12, 31));
    }
}
