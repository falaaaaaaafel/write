//! Footnotes and endnotes in the window: their buttons, their lists, and going from a mark to its note with the mouse.
use crate::{
    act::{Act, Drop},
    desk::Desk,
    kit::{big, group, small},
    popup::Item,
    size::px,
    theme::theme,
    window::Shell,
};
use gpui::{Context, IntoElement, MouseDownEvent, div, prelude::*};
use write_doc::NoteKind;
use write_session::Session;

/// How much of a note is shown where the mouse rests on its mark.
const TOLD: usize = 400;

impl Shell {
    pub(crate) fn footnotes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let here = self.session(cx, |s| {
            let inside = s.snapshot().note_with(s.selection().head.para).is_some();
            (s.can_note(), NoteKind::ALL.iter().any(|k| s.has_notes(*k)), inside)
        });
        let (can, some, inside) = here.unwrap_or_default();
        let column = || div().flex().flex_col().justify_center().gap(px(2.0));
        let cross = match inside {
            false => small("eye", t.violet, "Show Note", Act::CrossNote, some),
            true => small("eye", t.violet, "Back to Text", Act::CrossNote, true),
        };
        let row =
            div()
                .flex()
                .gap(px(2.0))
                .child(big("text-superscript", t.rose, "Insert Footnote", Act::Note(NoteKind::Foot), can))
                .child(
                    column()
                        .child(small("article", t.rose, "Insert Endnote", Act::Note(NoteKind::End), can))
                        .child(small("asterisk", t.rose, "Own Mark…", Act::OwnMark, can)),
                )
                .child(column().child(self.small_opener("arrow-down", t.violet, Drop::NextNote, some)).child(cross))
                .child(column().child(self.small_opener("swap", t.blue, Drop::ConvertNotes, some)).child(small(
                    "sliders-horizontal",
                    t.blue,
                    "Note Options…",
                    Act::NoteOptions,
                    true,
                )));
        group("Footnotes", row)
    }
}

/// Where one can go from here.
pub fn next_items(s: &Session) -> Vec<Item> {
    let t = theme();
    let [foot, end] = NoteKind::ALL.map(|k| s.has_notes(k));
    let go = |image, name, kind, after, on| Item::act(image, t.violet, name, Act::NextNote(kind, after), on);
    vec![
        go("arrow-down", "Next Footnote", NoteKind::Foot, true, foot),
        go("arrow-up", "Previous Footnote", NoteKind::Foot, false, foot),
        Item::Line,
        go("arrow-down", "Next Endnote", NoteKind::End, true, end),
        go("arrow-up", "Previous Endnote", NoteKind::End, false, end),
    ]
}

/// What notes can become of the other kind.
pub fn convert_items(s: &Session) -> Vec<Item> {
    let t = theme();
    let [foot, end] = NoteKind::ALL.map(|k| s.has_notes(k));
    let all = |image, name, kind, on| Item::act(image, t.blue, name, Act::ConvertNotes(kind), on);
    vec![
        all("arrow-line-down", "All Footnotes to Endnotes", Some(NoteKind::Foot), foot),
        all("arrow-line-up", "All Endnotes to Footnotes", Some(NoteKind::End), end),
        Item::Line,
        all("swap", "Swap Footnotes and Endnotes", None, foot || end),
    ]
}

/// What can be done with the note that the caret is in, or beside whose mark it is.
pub fn note_menu(s: &Session) -> Vec<Item> {
    let Some(note) = s.note_here() else { return vec![] };
    let t = theme();
    let inside = s.snapshot().note_with(s.selection().head.para).is_some();
    let [go, convert, delete] = match (note.kind, inside) {
        (NoteKind::Foot, false) => ["Go to Footnote", "Convert to Endnote", "Delete Footnote"],
        (NoteKind::Foot, true) => ["Go Back to the Text", "Convert to Endnote", "Delete Footnote"],
        (NoteKind::End, false) => ["Go to Endnote", "Convert to Footnote", "Delete Endnote"],
        (NoteKind::End, true) => ["Go Back to the Text", "Convert to Footnote", "Delete Endnote"],
    };
    vec![
        Item::act("eye", t.violet, go, Act::CrossNote, true),
        Item::act("swap", t.blue, convert, Act::ConvertNote, true),
        Item::act("trash", t.rose, delete, Act::DeleteNote, true),
        Item::act("sliders-horizontal", t.blue, "Note Options…", Act::NoteOptions, true),
        Item::Line,
    ]
}

/// The start of a text, cut off between two words.
pub fn start_of(text: &str) -> String {
    let Some((end, _)) = text.char_indices().nth(TOLD) else { return text.into() };
    let words = text[..end].rsplit_once(' ').map_or(&text[..end], |w| w.0);
    format!("{words}…")
}

impl Desk {
    /// Goes from the mark that was pressed twice to its note, or from the number of a note back to the text. Tells
    /// whether there was one.
    pub(crate) fn cross_at(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) -> bool {
        let Some((page, x, y)) = self.under(e.position).filter(|_| e.click_count == 2) else { return false };
        let note = self.session().borrow().note_under(page, x, y);
        note.is_some_and(|(note, _, number)| self.show(true, cx, |s| s.go_to_note(&note, !number)))
    }
}

/// The notes that become of the other kind: all of one, or all that there are.
pub fn convert(s: &mut Session, kind: Option<NoteKind>) -> Result<(), write_session::Error> {
    let kinds = kind.map_or(NoteKind::ALL.to_vec(), |k| vec![k]);
    let all: Vec<_> = kinds.into_iter().flat_map(|k| s.notes(k)).collect();
    s.convert_notes(&all)
}
