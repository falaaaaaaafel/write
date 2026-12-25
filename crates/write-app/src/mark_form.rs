//! Asks for a note that has a sign of the writer's own instead of a number.
use crate::{
    amount::Confirmed,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{card, framed, line, radio, segments},
    size::px,
    theme::theme,
};
use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role, SharedString,
    Subscription, Window, div, prelude::*,
};
use write_doc::{LONGEST_MARK, NoteKind};

/// Signs that are often used, in their usual order.
const SIGNS: [(&str, &str); 5] =
    [("*", "Asterisk"), ("†", "Dagger"), ("‡", "Double dagger"), ("§", "Section sign"), ("¶", "Paragraph sign")];
pub struct MarkForm {
    kind: NoteKind,
    mark: Entity<Field>,
    _watch: Subscription,
}

impl EventEmitter<Confirmed> for MarkForm {}

impl Focusable for MarkForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.mark.focus_handle(cx)
    }
}

impl MarkForm {
    pub fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let mark = cx.new(|cx| Field::new("Mark", "", w, cx));
        mark.update(cx, |f, cx| f.set(SIGNS[0].0, cx));
        let watch = cx.subscribe(&mark, |_, _, e: &Typed, cx| match e {
            Typed::Enter(_) => cx.emit(Confirmed),
            _ => cx.notify(),
        });
        MarkForm { kind: NoteKind::Foot, mark, _watch: watch }
    }
}

impl Render for MarkForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kinds = [("Footnote", NoteKind::Foot), ("Endnote", NoteKind::End)].map(|(name, kind)| {
            let pick = cx.listener(move |f: &mut Self, _, _, cx| {
                f.kind = kind;
                cx.notify();
            });
            radio(name, self.kind == kind).h(px(26.0)).px(px(14.0)).on_click(pick).child(name)
        });
        let on = usize::from(self.kind == NoteKind::End);
        let kinds = segments("mark-kinds", Some(on), kinds.into(), w, cx).role(Role::RadioGroup).aria_label("Kind");
        let field = framed(self.mark.focus_handle(cx).is_focused(w)).w(px(160.0));
        let field = field.child(div().flex_1().min_w_0().child(self.mark.clone()));
        let now = self.mark.read(cx).text().to_string();
        let t = theme();
        let signs = SIGNS.map(|(sign, name)| {
            let on = now == sign;
            radio(name, on)
                .size(px(44.0))
                .justify_center()
                .rounded(px(12.0))
                .text_size(px(20.0))
                .bg(if on { t.chosen } else { t.fill })
                .on_click(cx.listener(move |f, _, _, cx| f.mark.update(cx, |f, cx| f.set(sign, cx))))
                .child(sign)
        });
        let signs = div()
            .id("signs")
            .role(Role::RadioGroup)
            .aria_label("Usual signs")
            .flex()
            .justify_center()
            .gap(px(8.0))
            .children(signs);
        let lines = vec![line("Kind", kinds).into_any_element(), line("Mark", field).into_any_element()];
        div().flex().flex_col().gap(px(14.0)).child(card(None, lines)).child(signs)
    }
}

impl Form for Entity<MarkForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (400.0, None)
    }
    fn verb(&self, _: &App) -> &'static str {
        "Insert"
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let (kind, mark) = (f.kind, f.mark.read(cx).text().trim().to_string());
        match mark.chars().count() {
            0 => Err("Enter the mark, or choose one of the signs.".into()),
            n if n > LONGEST_MARK => Err(format!("Use at most {LONGEST_MARK} characters for the mark.").into()),
            _ if mark.contains(char::is_whitespace) => Err("Write the mark without spaces.".into()),
            _ => Ok(Some(Deed::change(move |s| s.insert_note(kind, Some(&mark))))),
        }
    }
}
