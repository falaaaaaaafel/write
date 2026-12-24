//! Text from the keyboard and from input methods, which put characters together from several keys.
//! They see the paragraph with the caret as their whole text, and count in UTF-16.
use crate::desk::Desk;
use gpui::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window};
use std::ops::Range;
use write_doc::{Pos, Selection};

/// How long the first `n` characters are in UTF-16.
fn wide(text: &str, n: usize) -> usize {
    text.chars().take(n).map(char::len_utf16).sum()
}

/// How many characters the first `n` units of UTF-16 are.
fn chars(text: &str, n: usize) -> usize {
    let mut at = 0;
    text.chars()
        .take_while(|c| {
            at += c.len_utf16();
            at <= n
        })
        .count()
}

impl Desk {
    /// The text of the paragraph with the caret.
    fn here(&self) -> (String, Selection) {
        let s = self.session().borrow();
        let text = s.snapshot().para(s.selection().head.para).map(|p| p.text.to_string());
        (text.unwrap_or_default(), s.selection())
    }

    /// Selects what an input method means by a range.
    fn select_here(&mut self, range: &Range<usize>) {
        let (text, sel) = self.here();
        let at = |n: usize| Pos { at: chars(&text, n), ..sel.head };
        self.session().borrow_mut().select(at(range.start), at(range.end));
    }
}

impl EntityInputHandler for Desk {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let (text, _) = self.here();
        let (from, to) = (chars(&text, range.start), chars(&text, range.end));
        adjusted.replace(wide(&text, from)..wide(&text, to));
        Some(text.chars().skip(from).take(to - from).collect())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let (text, sel) = self.here();
        let head = wide(&text, sel.head.at);
        // Of a selection over several paragraphs, only the end with the caret is in this text.
        let anchor = if sel.anchor.para == sel.head.para { wide(&text, sel.anchor.at) } else { head };
        Some(UTF16Selection { range: anchor.min(head)..anchor.max(head), reversed: head < anchor })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let (from, to) = self.session().borrow().composed()?;
        let (text, _) = self.here();
        Some(wide(&text, from.at)..wide(&text, to.at))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.session().borrow_mut().end_composing();
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Keys such as Escape also come with a character.
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        let composing = self.session().borrow().composed().is_some();
        if composing {
            self.edit(cx, |s| {
                let done = s.compose(&text, text.chars().count());
                s.end_composing();
                done
            });
        } else if !text.is_empty() {
            range.iter().for_each(|r| self.select_here(r));
            self.edit(cx, |s| s.input(&text));
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.session().borrow().composed().is_none() {
            range.iter().for_each(|r| self.select_here(r));
        }
        let caret = selected.map_or(usize::MAX, |r| chars(text, r.end));
        self.edit(cx, |s| s.compose(text, caret));
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.caret_bounds()
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counting_in_two_ways() {
        let text = "a😀é";
        assert_eq!((0..=3).map(|n| wide(text, n)).collect::<Vec<_>>(), [0, 1, 3, 4]);
        assert_eq!((0..=4).map(|n| chars(text, n)).collect::<Vec<_>>(), [0, 1, 1, 2, 3]);
    }
}
