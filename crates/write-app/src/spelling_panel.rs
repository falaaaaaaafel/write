//! The panel that leads from one mistake to the next. It lies over the pages, and the text can be worked on while it is
//! there: it is always about the mistake at the caret, or else the next one.
use crate::{
    act::{Act, Mend},
    desk::Desk,
    field::{Field, Typed},
    kit::{button, button_if, choice, icon, strong, text_box, tiny},
    size::px,
    spelling::{Words, reason, speller},
    theme::{floating, theme},
};
use gpui::{
    AnyElement, Context, Entity, FocusHandle, Focusable, IntoElement, MouseButton, Render, Role, SharedString,
    Subscription, Window, div, prelude::*,
};
use write_session::{Mistake, Session};

/// How much of the pages is behind it at most.
const HIGH: f32 = 268.0;

pub struct SpellingPanel {
    desk: Entity<Desk>,
    shown: bool,
    now: Option<Mistake>,
    /// What may have been meant.
    meant: Vec<SharedString>,
    /// What takes the place of the word.
    with: Entity<Field>,
    /// Whether there was a mistake since the panel was opened.
    some: bool,
    whole: FocusHandle,
    /// The main button where there is no box to write in: for a word that is there twice, and in the end.
    main: FocusHandle,
    _watch: [Subscription; 3],
}

impl SpellingPanel {
    pub fn new(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let with = cx.new(|cx| Field::new("Change to", "What it should say", w, cx));
        let watch = [
            cx.observe_in(&desk, w, |p, _, w, cx| {
                if p.shown {
                    p.look(w, cx);
                }
            }),
            cx.subscribe_in(&with, w, |p, _, e: &Typed, w, cx| match e {
                Typed::Enter(_) => p.change(false, w, cx),
                Typed::Changed(_) => cx.notify(),
                _ => {}
            }),
            cx.observe_global_in::<Words>(w, |p, w, cx| {
                if p.shown {
                    p.look(w, cx);
                }
            }),
        ];
        let (whole, main) = (cx.focus_handle(), cx.focus_handle().tab_stop(true));
        SpellingPanel { desk, shown: false, now: None, meant: vec![], with, some: false, whole, main, _watch: watch }
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Shows the panel and goes to the mistake at the caret or the next one.
    pub fn open(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        (self.shown, self.now, self.some) = (true, None, false);
        speller(cx);
        self.desk.update(cx, |d, cx| {
            d.mark(None, HIGH + 24.0, cx);
            d.session().borrow_mut().finish_word();
        });
        self.go_on(w, cx);
        self.take_focus(w, cx);
    }

    fn take_focus(&self, w: &mut Window, cx: &mut Context<Self>) {
        let box_is_there = self.now.as_ref().is_some_and(|m| !m.again);
        let first = if box_is_there { self.with.focus_handle(cx) } else { self.main.clone() };
        w.focus(&first, cx);
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.shown = false;
        self.desk.update(cx, |d, cx| d.mark(None, 0.0, cx));
        cx.notify();
    }

    /// Selects the mistake that the panel is about by now.
    fn go_on(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.desk.update(cx, |d, cx| {
            d.go_far(cx, |s| {
                if let Some(m) = s.mistake_here() {
                    let _ = s.select_mistake(&m);
                }
            });
        });
        self.look(w, cx);
    }

    /// Finds out what the panel is about, after the text or the caret changed.
    fn look(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let now = self.desk.read(cx).session().borrow().mistake_here();
        self.some |= now.is_some();
        if now != self.now || now.is_none() {
            let kind = |m: &Option<Mistake>| m.as_ref().map(|m| m.again);
            let moved = kind(&now) != kind(&self.now);
            let suggest = |s: &Session, m| s.suggestions(m).into_iter().map(SharedString::from).collect();
            let meant = now.as_ref().map(|m| suggest(&self.desk.read(cx).session().borrow(), m));
            self.meant = meant.unwrap_or_default();
            let first = self.meant.first().cloned().or(now.as_ref().map(|m| m.word.clone().into()));
            self.with.update(cx, |f, cx| f.set(&first.unwrap_or_default(), cx));
            self.now = now;
            // What had the focus may not be there any more.
            if moved && self.whole.contains_focused(w, cx) {
                self.take_focus(w, cx);
            }
        }
        cx.notify();
    }

    fn mend(&mut self, how: Mend, w: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.now.clone() else { return };
        self.desk.update(cx, |d, cx| d.mend(&m, &how, cx));
        self.go_on(w, cx);
    }

    /// Puts what is in the box in place of the word, here or everywhere.
    fn change(&mut self, everywhere: bool, w: &mut Window, cx: &mut Context<Self>) {
        let with: SharedString = self.with.read(cx).text().trim().to_string().into();
        // To write the same again is to say that it is right.
        let same = self.now.as_ref().is_some_and(|m| *m.word == *with);
        let how = match everywhere {
            _ if with.is_empty() => return,
            true if same => Mend::IgnoreAll,
            false if same => Mend::IgnoreOnce,
            true => Mend::Everywhere(with),
            false => Mend::With(with),
        };
        self.mend(how, w, cx);
    }

    /// The word, what is wrong with it, and what can be done.
    fn about(&self, m: &Mistake, w: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme();
        let row = || div().flex().flex_wrap().items_center().gap(px(6.0));
        let does = |name: &'static str, how: Mend, cx: &mut Context<Self>| {
            button(name, false).on_click(cx.listener(move |p, _, w, cx| p.mend(how.clone(), w, cx)))
        };
        let word = strong(div()).text_size(px(17.0)).line_height(px(24.0)).truncate().child(m.word.clone());
        let word = div()
            .id("mistake")
            .role(Role::Status)
            .aria_label(format!("{}: {}", m.word, reason(m)))
            .child(word)
            .child(div().text_size(px(12.0)).text_color(t.quiet).child(reason(m)));
        if m.again {
            let delete = button("Delete Repeated Word", true).track_focus(&self.main);
            let delete = delete.on_click(cx.listener(|p, _, w, cx| p.mend(Mend::Remove, w, cx)));
            let buttons = row().child(delete).child(does("Ignore Once", Mend::IgnoreOnce, cx));
            return vec![word.into_any_element(), buttons.into_any_element()];
        }
        let typed = SharedString::from(self.with.read(cx).text().trim().to_string());
        let meant = self.meant.iter().map(|word| {
            let (on, with) = (*word == typed, word.clone());
            choice(word.clone(), on)
                .debug_selector(|| format!("suggestion {word}"))
                .h(px(28.0))
                .px(px(12.0))
                .rounded_full()
                .border_1()
                .border_color(if on { t.chosen_edge } else { gpui::transparent_black() })
                .bg(if on { t.chosen } else { t.fill })
                .when(!on, |d| d.hover(|s| s.bg(t.press)))
                .focus_visible(|s| s.border_color(t.accent))
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.with.update(cx, |f, cx| f.set(&with, cx));
                    cx.notify();
                }))
                .child(word.clone())
        });
        let meant = match self.meant.is_empty() {
            true => div().text_color(t.quiet).child("No suggestions").into_any_element(),
            false => row()
                .id("suggestions")
                .role(Role::RadioGroup)
                .aria_label("Suggestions")
                .children(meant)
                .into_any_element(),
        };
        let some = !typed.is_empty();
        let main = |name, main, everywhere, cx: &mut Context<Self>| {
            button_if(some, button(name, main), cx.listener(move |p, _, w, cx| p.change(everywhere, w, cx)))
        };
        let change = row().child(text_box(&self.with, w, cx).flex_1().min_w(px(140.0)));
        let change = change.child(main("Change", true, false, cx)).child(main("Change All", false, true, cx));
        let leave = row()
            .child(does("Ignore Once", Mend::IgnoreOnce, cx))
            .child(does("Ignore All", Mend::IgnoreAll, cx))
            .child(does("Add to Dictionary", Mend::Learn, cx));
        vec![word.into_any_element(), meant, change.into_any_element(), leave.into_any_element()]
    }

    /// What there is to say when nothing is wrong.
    fn nothing(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = theme();
        let (unread, known) = {
            let s = self.desk.read(cx).session().borrow();
            (s.words_unread(), s.speller().is_some())
        };
        let (image, tone, said) = match known {
            true if self.some => ("check-circle", t.green, "No mistakes left"),
            true => ("check-circle", t.green, "No mistakes"),
            // It went wrong, which was said when it happened.
            false => ("warning-circle", t.amber, "The spelling of this document could not be checked"),
        };
        let more = match unread {
            0 => None,
            1 => Some("1 word is in a language without a dictionary and was not checked.".to_string()),
            n => Some(format!("{n} words are in languages without a dictionary and were not checked.")),
        };
        let label = more.as_ref().map_or(said.to_string(), |more| format!("{said}. {more}"));
        let said = div()
            .id("mistake")
            .role(Role::Status)
            .aria_label(label)
            .debug_selector(|| said.into())
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(icon(image, 22.0, tone))
            .child(strong(div()).child(said));
        let more = more.map(|m| div().debug_selector(|| "Not checked".into()).text_color(t.quiet).child(m));
        let done = button("Done", true).track_focus(&self.main).on_click(cx.listener(|_, _, w, cx| {
            w.dispatch_action(Box::new(crate::act::Do(Act::CloseSpelling)), cx);
        }));
        let mut out = vec![said.into_any_element()];
        out.extend(more.map(IntoElement::into_any_element));
        out.push(div().flex().child(done).into_any_element());
        out
    }
}

impl Render for SpellingPanel {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let left = self.desk.read(cx).session().borrow().mistakes_left();
        let inside = match self.now.clone() {
            Some(m) => self.about(&m, w, cx),
            None => self.nothing(cx),
        };
        let head = div().flex().items_center().justify_between().child(strong(div()).child("Spelling")).child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .children((left > 0).then(|| div().text_color(t.quiet).child(format!("{left} left"))))
                .child(tiny("x", "Close Spelling", Act::CloseSpelling, true)),
        );
        div()
            .id("spelling")
            .track_focus(&self.whole)
            .role(Role::Group)
            .aria_label("Spelling")
            .occlude()
            .w(px(400.0))
            .p(px(14.0))
            .rounded(px(24.0))
            .bg(t.surface)
            .shadow(floating())
            .flex()
            .flex_col()
            .gap(px(12.0))
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .child(head)
            .children(inside)
    }
}
