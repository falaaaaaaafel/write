//! A box for one line of text.
use crate::{
    act::{Act, Do, Put},
    clipboard::{self, Taken},
    keytips::{Does, listing},
    kit::{Blink, placed},
    size::px,
    theme::theme,
};
use gpui::{
    App, Bounds, Context, CursorStyle, ElementInputHandler, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    HitboxBehavior, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render,
    Role, ShapedLine, SharedString, Subscription, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window, canvas,
    div, fill, point, prelude::*, size,
};
use std::{ops::Range, rc::Rc};
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};
use write_session::Motion;

/// What the owner of a box may want to know.
pub enum Typed {
    /// The text is another one. The flag tells whether something was added to its end.
    Changed(bool),
    /// Enter was pressed, with Shift or without.
    Enter(bool),
    /// The key for up or down was pressed. The flag stands for down.
    Step(bool),
    /// The caret went somewhere else.
    Left,
}

pub struct Field {
    name: SharedString,
    /// What to say while the box is empty.
    hint: SharedString,
    text: String,
    /// What is selected lies between these, in bytes. The caret is at the head.
    anchor: usize,
    head: usize,
    /// What an input method is still putting together.
    marked: Option<Range<usize>>,
    past: Vec<(String, usize, usize)>,
    /// The first press selects all of the text.
    pub whole: bool,
    /// Which characters stand for something and are not letters of the text.
    pub signs: Option<fn(char) -> bool>,
    focus: FocusHandle,
    blink: Blink,
    held: bool,
    /// How far the text is moved to the left to show the caret.
    shift: Pixels,
    line: Option<(ShapedLine, Bounds<Pixels>)>,
    _watch: [Subscription; 2],
}

impl EventEmitter<Typed> for Field {}

impl Focusable for Field {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// How long the text before a byte is in UTF-16, which is what input methods count in.
fn units(text: &str, at: usize) -> usize {
    text[..at].chars().map(char::len_utf16).sum()
}

/// The byte after so many units of UTF-16.
fn byte(text: &str, n: usize) -> usize {
    let mut units = 0;
    let inside = |c: &char| {
        units += c.len_utf16();
        units <= n
    };
    text.chars().take_while(inside).map(char::len_utf8).sum()
}

/// Where the caret goes from a place in the text.
fn go(text: &str, at: usize, m: Motion) -> usize {
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    let words = || text.split_word_bound_indices().filter(|(_, w)| !w.trim().is_empty()).map(|(i, _)| i);
    match m {
        Motion::Left => cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0),
        Motion::Right => cursor.next_boundary(text, 0).ok().flatten().unwrap_or(text.len()),
        Motion::WordLeft => words().take_while(|i| *i < at).last().unwrap_or(0),
        Motion::WordRight => words().find(|i| *i > at).unwrap_or(text.len()),
        Motion::Up | Motion::LineStart | Motion::ParaUp | Motion::Start => 0,
        Motion::Down | Motion::LineEnd | Motion::ParaDown | Motion::End => text.len(),
    }
}

impl Field {
    pub fn new(name: impl Into<SharedString>, hint: &'static str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        let watch = [
            cx.on_focus(&focus, window, |f, _, cx| {
                // Coming here with a key selects the text, so that typing replaces it.
                if !f.held {
                    f.select_all(cx);
                }
                f.blink.stir(|f: &mut Field| &mut f.blink, cx);
            }),
            cx.on_blur(&focus, window, |f, _, cx| {
                f.blink.rest();
                (f.held, f.marked) = (false, None);
                cx.emit(Typed::Left);
                cx.notify();
            }),
        ];
        Field {
            name: name.into(),
            hint: hint.into(),
            text: String::new(),
            anchor: 0,
            head: 0,
            marked: None,
            past: vec![],
            whole: false,
            signs: None,
            focus,
            blink: Blink::default(),
            held: false,
            shift: px(0.0),
            line: None,
            _watch: watch,
        }
    }

    /// Gives it another name, as when it is about something else now.
    pub fn call(&mut self, name: SharedString, cx: &mut Context<Self>) {
        self.name = name;
        cx.notify();
    }

    pub fn name(&self) -> &SharedString {
        &self.name
    }
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Writes something in place of what is selected, as if it was typed.
    pub fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        self.put(self.chosen(), text, cx);
    }

    /// Puts another text into the box. Nobody is told, as nobody typed it.
    pub fn set(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.text != text {
            self.text = text.into();
            self.past.clear();
            self.marked = None;
            self.select_all(cx);
        }
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        (self.anchor, self.head) = (0, self.text.len());
        cx.notify();
    }

    /// Offers the rest of a text that was begun. The next key replaces it, unless it is taken.
    pub fn complete(&mut self, whole: &str, cx: &mut Context<Self>) {
        self.anchor = whole.len();
        self.head = self.text.len();
        self.text = whole.into();
        cx.notify();
    }

    fn chosen(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    fn put(&mut self, range: Range<usize>, new: &str, cx: &mut Context<Self>) {
        if self.marked.is_none() {
            self.past.push((self.text.clone(), self.anchor, self.head));
        }
        let at_end = range.end == self.text.len() && !new.is_empty();
        // A box has one line.
        let new: String = new.lines().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).collect();
        self.head = range.start + new.len();
        self.anchor = self.head;
        self.text.replace_range(range, &new);
        self.told(at_end, cx);
    }

    fn told(&mut self, more: bool, cx: &mut Context<Self>) {
        self.blink.stir(|f: &mut Field| &mut f.blink, cx);
        cx.emit(Typed::Changed(more));
    }

    fn run(&mut self, Put(act): &Put, w: &mut Window, cx: &mut Context<Self>) {
        let some = self.anchor != self.head;
        match act {
            Act::Go(Motion::Up, _) => cx.emit(Typed::Step(false)),
            Act::Go(Motion::Down, _) => cx.emit(Typed::Step(true)),
            Act::Enter => cx.emit(Typed::Enter(false)),
            Act::LineBreak => cx.emit(Typed::Enter(true)),
            // From the end of a box on the ribbon it goes on to what stands beside it.
            Act::Go(m @ (Motion::Left | Motion::Right), false)
                if !some
                    && go(&self.text, self.head, *m) == self.head
                    && w.context_stack().iter().any(|c| c.contains("Ribbon")) =>
            {
                w.dispatch_action(Box::new(Do(Act::Along(*m == Motion::Right))), cx)
            }
            Act::Go(m, extend) => {
                self.head = match (*m, *extend || !some) {
                    (Motion::Left, false) => self.chosen().start,
                    (Motion::Right, false) => self.chosen().end,
                    (m, _) => go(&self.text, self.head, m),
                };
                if !extend {
                    self.anchor = self.head;
                }
                self.blink.stir(|f: &mut Field| &mut f.blink, cx);
            }
            Act::Erase(m) => {
                if !some {
                    self.anchor = go(&self.text, self.head, *m);
                }
                if self.anchor != self.head {
                    self.put(self.chosen(), "", cx);
                }
            }
            Act::SelectAll => self.select_all(cx),
            Act::Copy | Act::Cut => {
                if some {
                    let text = self.text[self.chosen()].to_string();
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                    if *act == Act::Cut {
                        self.put(self.chosen(), "", cx);
                    }
                }
            }
            Act::Paste | Act::PasteText => {
                let text = match clipboard::take(cx) {
                    Some(Taken::Clip(c)) => c.text().to_string(),
                    Some(Taken::Text(t)) => t,
                    Some(Taken::Picture(_)) | None => return,
                };
                self.put(self.chosen(), text.trim_end_matches('\n'), cx);
            }
            Act::Undo => {
                if let Some(old) = self.past.pop() {
                    (self.text, self.anchor, self.head) = old;
                    self.told(false, cx);
                }
            }
            _ => {}
        }
    }

    // --- The mouse ------------------------------------------------------------------------------

    fn at(&self, p: Point<Pixels>) -> usize {
        // In an empty box the line is the hint, which has no places of its own.
        let line = self.line.as_ref().filter(|_| !self.text.is_empty());
        line.map_or(0, |(line, b)| line.closest_index_for_x(p.x - b.left() + self.shift).min(self.text.len()))
    }

    fn on_down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let first = !self.focus.is_focused(w);
        self.held = true;
        w.focus(&self.focus, cx);
        w.prevent_default();
        if e.click_count > 2 || (first && self.whole) {
            self.held = false;
            return self.select_all(cx);
        }
        self.head = self.at(e.position);
        if !e.modifiers.shift {
            self.anchor = self.head;
        }
        if e.click_count == 2 {
            let word = self.text.split_word_bound_indices().find(|(i, w)| self.head < i + w.len());
            (self.anchor, self.head) = word.map_or((0, self.text.len()), |(i, w)| (i, i + w.len()));
        }
        self.blink.stir(|f: &mut Field| &mut f.blink, cx);
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn shape(&mut self, b: Bounds<Pixels>, w: &mut Window) {
        let (style, t) = (w.text_style(), theme());
        let empty = self.text.is_empty();
        let shown: SharedString = if empty { self.hint.clone() } else { self.text.clone().into() };
        let run = |len: usize, underline: bool, sign: bool| TextRun {
            len,
            font: style.font(),
            color: if empty {
                t.faint
            } else if sign {
                t.accent
            } else {
                style.color
            },
            background_color: None,
            underline: underline.then_some(UnderlineStyle { thickness: px(1.0), ..Default::default() }),
            strikethrough: None,
        };
        let marked = self.marked.clone().unwrap_or(0..0);
        let signs = self.signs.filter(|_| !empty);
        let look = |(at, c): (usize, char)| (c.len_utf8(), marked.contains(&at), signs.is_some_and(|f| f(c)));
        let mut runs: Vec<TextRun> = Vec::new();
        let mut last = None;
        for (len, underline, sign) in shown.char_indices().map(look) {
            match runs.last_mut().filter(|_| last == Some((underline, sign))) {
                Some(r) => r.len += len,
                None => runs.push(run(len, underline, sign)),
            }
            last = Some((underline, sign));
        }
        let line = w.text_system().shape_line(shown, style.font_size.to_pixels(w.rem_size()), &runs, None);
        let (x, room) = (if empty { px(0.0) } else { line.x_for_index(self.head) }, b.size.width - px(2.0));
        self.shift = self.shift.max(x - room).min(x).min((line.width() - room).max(px(0.0))).max(px(0.0));
        if !self.focus.is_focused(w) {
            self.shift = px(0.0);
        }
        self.line = Some((line, b));
    }

    fn paint(&self, b: Bounds<Pixels>, w: &mut Window, cx: &mut App) {
        let Some((line, _)) = &self.line else { return };
        let (t, focused) = (theme(), self.focus.is_focused(w));
        let x = |at: usize| if self.text.is_empty() { b.left() } else { b.left() - self.shift + line.x_for_index(at) };
        w.with_content_mask(Some(gpui::ContentMask { bounds: b }), |w| {
            let chosen = self.chosen();
            if focused && !chosen.is_empty() {
                let (from, to) = (x(chosen.start), x(chosen.end));
                w.paint_quad(fill(Bounds::new(point(from, b.top()), size(to - from, b.size.height)), t.select[0]));
            }
            let _ = line.paint(point(b.left() - self.shift, b.top()), b.size.height, TextAlign::Left, None, w, cx);
            if focused && self.blink.lit && chosen.is_empty() {
                let caret = Bounds::new(point(x(self.head), b.top() + px(1.0)), size(px(1.5), b.size.height - px(2.0)));
                w.paint_quad(fill(caret, t.accent));
            }
        });
    }
}

impl Render for Field {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (me, him) = (cx.entity(), cx.entity());
        let name = self.name.clone();
        placed(div().id("field"), &Rc::default())
            .key_context("Field")
            .track_focus(&self.focus)
            .role(Role::TextInput)
            .aria_label(self.name.clone())
            .aria_value(self.text.clone())
            .aria_placeholder(self.hint.clone())
            .debug_selector(|| name.to_string())
            .child(listing(self.name.clone(), Does::Focus(self.focus.clone())))
            .on_action(cx.listener(Self::run))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_down))
            .cursor(CursorStyle::IBeam)
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .child(
                canvas(
                    move |b, w, cx| {
                        me.update(cx, |f, _| f.shape(b, w));
                        w.insert_hitbox(b, HitboxBehavior::Normal)
                    },
                    move |b, _, w, cx| {
                        let focus = him.read(cx).focus.clone();
                        him.update(cx, |f, cx| f.paint(b, w, cx));
                        w.handle_input(&focus, ElementInputHandler::new(b, him.clone()), cx);
                        if !him.read(cx).held {
                            return;
                        }
                        // Selecting goes on outside the box while the button is held down.
                        let f = him.clone();
                        w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                            if phase.bubble() && e.pressed_button == Some(MouseButton::Left) {
                                f.update(cx, |f, cx| {
                                    f.head = f.at(e.position);
                                    cx.notify();
                                });
                            }
                        });
                        w.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                            if phase.bubble() {
                                him.update(cx, |f, _| f.held = false);
                            }
                        });
                    },
                )
                .w_full()
                .h(px(18.0)),
            )
    }
}

impl EntityInputHandler for Field {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let (from, to) = (byte(&self.text, range.start), byte(&self.text, range.end));
        adjusted.replace(units(&self.text, from)..units(&self.text, to));
        Some(self.text[from..to].into())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let r = self.chosen();
        let range = units(&self.text, r.start)..units(&self.text, r.end);
        Some(UTF16Selection { range, reversed: self.head < self.anchor })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let r = self.marked.clone()?;
        Some(units(&self.text, r.start)..units(&self.text, r.end))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|r| byte(&self.text, r.start)..byte(&self.text, r.end));
        let was = self.marked.clone();
        let range = range.or(was.clone()).unwrap_or(self.chosen());
        // Keys such as Escape also come with a character.
        if was.is_some() || text.chars().any(|c| !c.is_control()) {
            self.put(range, text, cx);
        }
        self.marked = None;
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|r| byte(&self.text, r.start)..byte(&self.text, r.end));
        let range = range.or(self.marked.clone()).unwrap_or(self.chosen());
        let from = range.start;
        self.put(range, text, cx);
        self.marked = Some(from..self.head).filter(|r| !r.is_empty());
        if let Some(r) = selected {
            (self.anchor, self.head) = (from + byte(text, r.start), from + byte(text, r.end));
        }
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (line, b) = self.line.as_ref()?;
        let x = if self.text.is_empty() { px(0.0) } else { line.x_for_index(byte(&self.text, range.start)) };
        Some(Bounds::new(point(b.left() + x - self.shift, b.top()), size(px(1.0), b.size.height)))
    }

    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(units(&self.text, self.at(p)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counting_in_two_ways() {
        let text = "a😀é";
        assert_eq!([0, 1, 5, 7].map(|n| units(text, n)), [0, 1, 3, 4]);
        assert_eq!([0, 1, 2, 3, 4, 9].map(|n| byte(text, n)), [0, 1, 1, 5, 7, 7]);
    }

    #[test]
    fn going_through_a_line() {
        let text = "Times New  Roman";
        assert_eq!([Motion::Left, Motion::Right, Motion::WordLeft].map(|m| go(text, 6, m)), [5, 7, 0]);
        assert_eq!([0, 6, 11].map(|at| go(text, at, Motion::WordRight)), [6, 11, 16]);
        assert_eq!([Motion::LineStart, Motion::End].map(|m| go(text, 6, m)), [0, 16]);
        assert_eq!(go("e\u{301}a", 0, Motion::Right), 3);
    }
}
