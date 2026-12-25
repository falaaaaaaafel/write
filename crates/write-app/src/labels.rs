//! The labels that captions can have.
use crate::choices::settings;
use gpui::App;
use write_session::{Captioned, Session};

/// Those that are always there to choose from.
const USUAL: [&str; 3] = ["Figure", "Table", "Equation"];

/// All that there is to choose from: those of the document, then those that were used lately, and the usual ones.
pub fn labels(s: &Session, cx: &App) -> Vec<String> {
    let mut all: Vec<String> = s.caption_kinds().into_iter().map(|k| k.label).collect();
    let more = settings(cx).labels.into_iter().map(|l| l.1).chain(USUAL.map(String::from));
    for label in more {
        if !all.iter().any(|l| l.to_lowercase() == label.to_lowercase()) {
            all.push(label);
        }
    }
    all
}

/// The label for something in a document that has no caption of that kind yet.
pub fn first_label(what: Captioned, cx: &App) -> String {
    let last = settings(cx).labels.into_iter().find(|l| l.0 == what).map(|l| l.1);
    last.unwrap_or_else(|| if what == Captioned::Table { "Table" } else { "Figure" }.into())
}
