//! The clipboard. Other programs get plain text. Between documents of Write everything is kept.
use gpui::{App, ClipboardItem, Global};
use std::{
    rc::Rc,
    sync::atomic::{AtomicU32, Ordering},
};
use write_doc::Clip;

/// What was copied here last, and the mark by which to see that the clipboard still holds that.
struct Shelf {
    mark: String,
    clip: Rc<Clip>,
}

impl Global for Shelf {}

pub enum Taken {
    Clip(Rc<Clip>),
    Text(String),
}

pub fn put(clip: Clip, cx: &mut App) {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let mark = format!("write-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(clip.text().into(), mark.clone()));
    cx.set_global(Shelf { mark, clip: Rc::new(clip) });
}

pub fn take(cx: &App) -> Option<Taken> {
    let item = cx.read_from_clipboard()?;
    let shelf = cx.try_global::<Shelf>().filter(|s| item.metadata() == Some(&s.mark));
    match shelf {
        Some(s) => Some(Taken::Clip(s.clip.clone())),
        None => item.text().filter(|t| !t.is_empty()).map(Taken::Text),
    }
}
