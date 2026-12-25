//! Short labels made of the names and the year of a source, such as `Doe65`.
use crate::item::Item;

pub(crate) fn label(item: &Item) -> String {
    let names = ["author", "editor", "translator"].iter().map(|n| item.names(n)).find(|n| !n.is_empty());
    let names = names.unwrap_or_default();
    // So many letters of each of them.
    let counts: &[usize] = match names.len() {
        0 | 1 => &[4],
        2 => &[2, 2],
        3 => &[2, 1, 1],
        _ => &[1, 1, 1, 1],
    };
    let mut out = String::new();
    for (n, count) in names.iter().zip(counts) {
        let said = if n.whole.is_empty() { &n.family } else { &n.whole };
        out.extend(said.chars().filter(|c| c.is_alphanumeric()).take(*count));
    }
    if names.is_empty() {
        let title = item.text("title").unwrap_or_default();
        out.extend(title.chars().filter(|c| c.is_alphanumeric()).take(4));
    }
    if let Some(year) = item.date("issued").map(|d| d.from.year).filter(|y| *y != 0) {
        out += &format!("{:02}", year.rem_euclid(100));
    }
    out
}
