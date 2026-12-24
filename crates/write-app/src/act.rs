//! What the user can ask for, however they ask: with a button, a key or the mouse.
use crate::spread::Zoom;
use gpui::{Action, App, KeyBinding, SharedString};
use std::path::PathBuf;
use write_session::Motion;

/// What happens once a document is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Stay,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    New,
    Open,
    OpenFile(PathBuf),
    Save(After),
    SaveAs(After),
    /// Saves in this file or the document's own, whatever is there now.
    SaveOver(Option<PathBuf>, After),
    Close,
    /// Closes and lets go of what is not saved.
    Abandon,
    /// Opens the copy that was left behind when Write stopped, or throws it away.
    Recover,
    Discard,

    ZoomIn,
    ZoomOut,
    Zoom(Zoom),
    ToggleNav,
    NextPage,
    PreviousPage,

    /// Moves the caret. With the flag, what it passes is selected.
    Go(Motion, bool),
    /// Moves the caret by a screen, down or up.
    Screen(bool, bool),
    SelectAll,
    Type(&'static str),
    Enter,
    LineBreak,
    /// A tab, or back to the cell before.
    Tab(bool),
    Erase(Motion),
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    PasteText,

    /// The menu at the caret.
    Menu,
    /// Leads through the controls of the window.
    FocusNext,
    FocusPrevious,
    FocusRibbon,
    /// Leaves a menu, a question or the ribbon.
    Escape,
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = write, no_json)]
pub struct Do(pub Act);

/// Where a key works: everywhere, or only while a part of the window has the focus.
type Place = Option<&'static str>;
const DESK: Place = Some("Desk");
const LIST: Place = Some("List");

/// Keys as in Word. The first key of an act is the one shown next to it.
fn keys() -> Vec<(&'static str, Act, Place)> {
    use Act::*;
    use Motion::*;
    let mut out = vec![
        ("ctrl-n", New, None),
        ("ctrl-o", Open, None),
        ("ctrl-s", Save(After::Stay), None),
        ("shift-f12", Save(After::Stay), None),
        ("f12", SaveAs(After::Stay), None),
        ("ctrl-w", Close, None),
        ("ctrl-f4", Close, None),
        ("ctrl-pagedown", NextPage, None),
        ("ctrl-pageup", PreviousPage, None),
        ("ctrl-a", SelectAll, None),
        ("ctrl-z", Undo, None),
        ("alt-backspace", Undo, None),
        ("ctrl-y", Redo, None),
        ("ctrl-x", Cut, None),
        ("shift-delete", Cut, None),
        ("ctrl-c", Copy, None),
        ("ctrl-insert", Copy, None),
        ("ctrl-v", Paste, None),
        ("shift-insert", Paste, None),
        ("ctrl-shift-v", PasteText, None),
        ("tab", FocusNext, None),
        ("shift-tab", FocusPrevious, None),
        ("f6", FocusRibbon, None),
        ("f10", FocusRibbon, None),
        ("escape", Escape, None),
        ("down", FocusNext, LIST),
        ("up", FocusPrevious, LIST),
        ("right", FocusNext, LIST),
        ("left", FocusPrevious, LIST),
        ("shift-f10", Menu, DESK),
        ("menu", Menu, DESK),
        ("enter", Enter, DESK),
        ("shift-enter", LineBreak, DESK),
        ("tab", Tab(false), DESK),
        ("shift-tab", Tab(true), DESK),
        ("ctrl-tab", Type("\t"), DESK),
        ("ctrl-shift-space", Type("\u{a0}"), DESK),
        ("backspace", Erase(Left), DESK),
        ("shift-backspace", Erase(Left), DESK),
        ("delete", Erase(Right), DESK),
        ("ctrl-backspace", Erase(WordLeft), DESK),
        ("ctrl-delete", Erase(WordRight), DESK),
        ("pagedown", Screen(true, false), DESK),
        ("pageup", Screen(false, false), DESK),
        ("shift-pagedown", Screen(true, true), DESK),
        ("shift-pageup", Screen(false, true), DESK),
    ];
    let moves = [
        ("left", "shift-left", Left),
        ("right", "shift-right", Right),
        ("up", "shift-up", Up),
        ("down", "shift-down", Down),
        ("home", "shift-home", LineStart),
        ("end", "shift-end", LineEnd),
        ("ctrl-left", "ctrl-shift-left", WordLeft),
        ("ctrl-right", "ctrl-shift-right", WordRight),
        ("ctrl-up", "ctrl-shift-up", ParaUp),
        ("ctrl-down", "ctrl-shift-down", ParaDown),
        ("ctrl-home", "ctrl-shift-home", Start),
        ("ctrl-end", "ctrl-shift-end", End),
    ];
    out.extend(moves.iter().flat_map(|(k, s, m)| [(*k, Go(*m, false), DESK), (*s, Go(*m, true), DESK)]));
    out
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(keys().into_iter().map(|(k, a, place)| KeyBinding::new(k, Do(a), place)));
}

/// How to press the keys of an act, for example “Ctrl+N”.
pub fn key_name(act: &Act) -> Option<SharedString> {
    let (key, ..) = keys().into_iter().find(|(_, a, _)| a == act)?;
    let name = |p: &str| match p {
        "pagedown" => "Page Down".into(),
        "pageup" => "Page Up".into(),
        p => p[..1].to_uppercase() + &p[1..],
    };
    Some(key.split('-').map(name).collect::<Vec<_>>().join("+").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_in_words() {
        assert_eq!(key_name(&Act::New).unwrap(), "Ctrl+N");
        assert_eq!(key_name(&Act::SaveAs(After::Stay)).unwrap(), "F12");
        assert_eq!(key_name(&Act::PasteText).unwrap(), "Ctrl+Shift+V");
        assert_eq!(key_name(&Act::NextPage).unwrap(), "Ctrl+Page Down");
        assert_eq!(key_name(&Act::ToggleNav), None);
    }

    #[test]
    fn no_key_does_two_things() {
        let mut k: Vec<_> = keys().into_iter().map(|k| (k.0, k.2)).collect();
        k.sort_unstable();
        assert!(k.windows(2).all(|w| w[0] != w[1]));
    }

    /// Word uses these for something else, so they must not zoom here.
    #[test]
    fn keys_that_wait_for_their_use_in_word() {
        for key in ["ctrl-=", "ctrl--", "ctrl-0", "ctrl-shift-s"] {
            assert!(keys().iter().all(|k| k.0 != key), "{key}");
        }
    }
}
