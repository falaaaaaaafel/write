//! What the user can ask for, however they ask: with a button, a key or the mouse.
use crate::spread::Zoom;
use gpui::{Action, App, KeyBinding, SharedString};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    New,
    Open,
    OpenFile(PathBuf),
    Close,
    ZoomIn,
    ZoomOut,
    Zoom(Zoom),
    ToggleNav,
    /// Moves the desk by this part of its height.
    Scroll(f32),
    GoStart,
    GoEnd,
    NextPage,
    PreviousPage,
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = write, no_json)]
pub struct Do(pub Act);

/// Keys as in Word. The first key of an act is the one shown next to it.
fn keys() -> Vec<(&'static str, Act)> {
    use Act::*;
    vec![
        ("ctrl-n", New),
        ("ctrl-o", Open),
        ("ctrl-w", Close),
        ("ctrl-f4", Close),
        ("ctrl-=", ZoomIn),
        ("ctrl-+", ZoomIn),
        ("ctrl--", ZoomOut),
        ("ctrl-0", Zoom(crate::spread::Zoom::Free(1.0))),
        ("pagedown", Scroll(0.9)),
        ("pageup", Scroll(-0.9)),
        ("down", Scroll(0.08)),
        ("up", Scroll(-0.08)),
        ("ctrl-home", GoStart),
        ("ctrl-end", GoEnd),
        ("ctrl-pagedown", NextPage),
        ("ctrl-pageup", PreviousPage),
    ]
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(keys().into_iter().map(|(k, a)| KeyBinding::new(k, Do(a), None)));
}

/// How to press the keys of an act, for example “Ctrl+N”.
pub fn key_name(act: &Act) -> Option<SharedString> {
    let (key, _) = keys().into_iter().find(|(_, a)| a == act)?;
    // The minus key is written like the sign between keys.
    let (parts, last) = key.strip_suffix("--").map_or((key, None), |k| (k, Some("−")));
    let mut names: Vec<String> = parts
        .split('-')
        .map(|p| match p {
            "pagedown" => "Page Down".into(),
            "pageup" => "Page Up".into(),
            "=" => "+".into(),
            p => p[..1].to_uppercase() + &p[1..],
        })
        .collect();
    names.extend(last.map(str::to_string));
    Some(names.join("+").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_in_words() {
        assert_eq!(key_name(&Act::New).unwrap(), "Ctrl+N");
        assert_eq!(key_name(&Act::ZoomOut).unwrap(), "Ctrl+−");
        assert_eq!(key_name(&Act::ZoomIn).unwrap(), "Ctrl++");
        assert_eq!(key_name(&Act::NextPage).unwrap(), "Ctrl+Page Down");
        assert_eq!(key_name(&Act::ToggleNav), None);
    }

    #[test]
    fn no_key_does_two_things() {
        let mut k: Vec<_> = keys().into_iter().map(|k| k.0).collect();
        k.sort_unstable();
        assert!(k.windows(2).all(|w| w[0] != w[1]));
    }
}
