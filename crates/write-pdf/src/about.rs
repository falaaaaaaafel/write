//! What a file says about itself, and the numbers of its pages.
use crate::Source;
use krilla::{
    metadata::{DateTime, Metadata},
    page::{NumberingStyle, PageLabel},
};
use std::{num::NonZeroU32, ops::Range, time::SystemTime};
use write_doc::{model::Props, time::Moment, xml::parse_part};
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
    let Moment { year, month, day, hour, minute, second } = Moment::of(seconds);
    let time = DateTime::new(year).month(month).day(day).hour(hour).minute(minute).second(second);
    time.utc_offset_hour(0).utc_offset_minute(0)
}

/// What to call each of these pages, unless they are simply counted from 1.
pub fn labels(layout: &Layout, pages: Range<usize>) -> Vec<Option<PageLabel>> {
    let of = |n: usize| {
        let page = &layout.pages[n];
        let section = &layout.sections[page.section];
        let style = match &*section.number_format {
            "decimal" => Some(NumberingStyle::Arabic),
            "lowerRoman" => Some(NumberingStyle::LowerRoman),
            "upperRoman" => Some(NumberingStyle::UpperRoman),
            "lowerLetter" => Some(NumberingStyle::LowerAlpha),
            "upperLetter" => Some(NumberingStyle::UpperAlpha),
            _ => None,
        };
        let number = u32::try_from(page.number).ok().and_then(NonZeroU32::new);
        match style.filter(|_| number.is_some() && section.chapter.is_none()) {
            Some(style) => (style == NumberingStyle::Arabic, PageLabel::new(Some(style), None, number)),
            None => (false, PageLabel::new(None, Some(page.label.clone()), None)),
        }
    };
    let simple = pages.clone().enumerate().all(|(i, n)| of(n).0 && layout.pages[n].number as usize == i + 1);
    pages.map(|n| (!simple).then(|| of(n).1)).collect()
}
