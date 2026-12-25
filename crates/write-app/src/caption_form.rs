//! Asks for the caption of a picture or a table: its label, how it is numbered, and its text.
use crate::{
    amount::Confirmed,
    choices::{choose, settings},
    combo::{Combo, Leaving},
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{card, framed, icon, line, radio, segments, switch_line},
    labels::{first_label, labels},
    numbering::{Numbering, hinted},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role,
    SharedString, Subscription, Window, div, prelude::*,
};
use write_doc::{Caption, CaptionNumbers, page::NUMBERINGS};
use write_session::{AutoCaption, Captioned, Settings};

const PLACES: [&str; 2] = ["Above", "Below"];

pub struct CaptionForm {
    desk: Entity<Desk>,
    what: Captioned,
    text: Entity<Field>,
    label: Entity<Combo>,
    /// The label that the numbers below are for.
    known: SharedString,
    /// The name of the format of these in files, which can be one that the list does not have.
    format: &'static str,
    numbers: Numbering,
    /// It shows its number without the label.
    bare: bool,
    above: bool,
    /// What the caption says so far.
    told: SharedString,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for CaptionForm {}

impl Focusable for CaptionForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.text.focus_handle(cx)
    }
}

/// The captions that new pictures, or new tables, get by themselves.
fn auto(s: &mut Settings, tables: bool) -> &mut Option<AutoCaption> {
    if tables { &mut s.table_caption } else { &mut s.picture_caption }
}

impl CaptionForm {
    pub fn new(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = desk.read(cx).session().clone();
        let s = session.borrow();
        let what = s.captioned().unwrap_or(Captioned::Text);
        let (label, above) = s.usual_caption().unwrap_or_default();
        let label = label.unwrap_or_else(|| first_label(what, cx));
        let text = cx.new(|cx| Field::new("Text", "What it shows", w, cx));
        let options = labels(&s, cx).into_iter().map(SharedString::from).collect();
        let label = cx.new(|cx| {
            let mut c = Combo::new("Label", options, true, Leaving::Keeps, w, cx);
            c.put(label.into(), cx);
            c
        });
        let (numbers, mut watch) = Numbering::new(&s, w, cx);
        drop(s);
        watch.extend([
            cx.subscribe(&text, |f, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                _ => f.look(cx),
            }),
            cx.subscribe(&label, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.observe(&label, |f, _, cx| f.look(cx)),
            cx.observe_self(|f, cx| f.look(cx)),
        ]);
        let (known, told) = (SharedString::default(), SharedString::default());
        let mut form = CaptionForm {
            desk,
            what,
            text,
            label,
            known,
            format: NUMBERINGS[0],
            numbers,
            bare: false,
            above,
            told,
            _watch: watch,
        };
        form.look(cx);
        form
    }

    /// The caption that the form asks for now.
    fn asked(&self, cx: &App) -> Caption {
        let (format, chapter) = self.numbers.value(cx);
        let format = NUMBERINGS.iter().find(|n| **n == &*format).copied().unwrap_or(self.format);
        Caption {
            label: self.label.read(cx).value(cx).trim().into(),
            numbers: CaptionNumbers { format, chapter },
            text: self.text.read(cx).text().into(),
            bare: self.bare,
        }
    }

    /// Looks at how it will come out. Captions with the same label are all numbered in the same way.
    fn look(&mut self, cx: &mut Context<Self>) {
        let label = self.label.read(cx).value(cx);
        if label != self.known {
            let kinds = self.desk.read(cx).session().borrow().caption_kinds();
            let same = kinds.into_iter().find(|k| k.label.to_lowercase() == label.trim().to_lowercase());
            let numbers = same.map(|k| k.numbers).unwrap_or_default();
            self.format = numbers.format;
            self.numbers.set(numbers.format, numbers.chapter, cx);
            self.known = label;
        }
        let told = self.desk.read(cx).session().borrow().next_caption(&self.asked(cx), self.above);
        if self.told != told {
            self.told = told.into();
            cx.notify();
        }
    }

    // --- Drawing --------------------------------------------------------------------------------

    /// The caption beside what it is for.
    fn sheet(&self) -> AnyElement {
        let t = theme();
        let (image, tone) = match self.what {
            Captioned::Picture => ("image", t.amber),
            Captioned::Table => ("table", t.green),
            Captioned::Text => ("text-align-left", t.blue),
        };
        let thing = div().w(px(150.0)).h(px(58.0)).flex_none().rounded(px(10.0)).bg(tone.opacity(0.16));
        let thing = thing.flex().items_center().justify_center().child(icon(image, 26.0, tone));
        let words =
            div().id("preview").role(Role::Note).aria_label(self.told.clone()).debug_selector(|| "preview".into());
        let words = words.max_w_full().text_size(px(13.0)).text_center().child(self.told.clone());
        let sheet = div().min_h(px(124.0)).p(px(14.0)).rounded(px(16.0)).bg(t.fill);
        let sheet = sheet.flex().flex_col().items_center().justify_center().gap(px(8.0));
        match self.above {
            true => sheet.child(words).child(thing).into_any_element(),
            false => sheet.child(thing).child(words).into_any_element(),
        }
    }

    /// A switch for the captions that everything new of a kind gets.
    fn auto_line(&self, tables: bool, cx: &mut Context<Self>) -> AnyElement {
        let on = auto(&mut settings(cx), tables).clone();
        let (name, meaning) = match tables {
            false => ("Caption new pictures", "Each one gets this label and a number, at this place."),
            true => ("Caption new tables", "Each one gets this label and a number, at this place."),
        };
        let line = switch_line(name, meaning, Some(on.is_some()));
        let line = line.on_click(cx.listener(move |f, _, _, cx| {
            let label = f.label.read(cx).value(cx).trim().to_string();
            let label = if label.is_empty() { first_label(f.what, cx) } else { label };
            let new = AutoCaption { label, above: f.above };
            choose(cx, |s| {
                let now = auto(s, tables);
                *now = now.is_none().then_some(new);
            });
            cx.notify();
        }));
        line.into_any_element()
    }
}

impl Render for CaptionForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = framed(self.text.focus_handle(cx).is_focused(w)).w(px(300.0));
        let text = line("Text", text.child(div().flex_1().min_w_0().child(self.text.clone())));
        let label = line("Label", div().w(px(300.0)).child(self.label.clone()));
        let places = PLACES.iter().enumerate().map(|(i, name)| {
            let above = i == 0;
            radio(name, self.above == above)
                .h(px(26.0))
                .px(px(14.0))
                .on_click(cx.listener(move |f, _, _, cx| {
                    f.above = above;
                    cx.notify();
                }))
                .child(*name)
        });
        let places = segments("caption-places", Some(usize::from(!self.above)), places.collect(), w, cx);
        let places = line("Place", places.role(Role::RadioGroup).aria_label("Place"));
        let shown = switch_line("Label in front of the number", "", Some(!self.bare));
        let shown = shown.on_click(cx.listener(|f, _, _, cx| {
            f.bare = !f.bare;
            cx.notify();
        }));
        let mut how = vec![self.numbers.format()];
        how.extend(self.numbers.chapter("As in 2-1, for the first one in chapter 2.", |f| &mut f.numbers, cx));
        // Those of the other kind are of no interest here, but text has none of its own.
        let kinds: &[bool] = match self.what {
            Captioned::Picture => &[false],
            Captioned::Table => &[true],
            Captioned::Text => &[false, true],
        };
        let autos = kinds.iter().map(|tables| self.auto_line(*tables, cx)).collect();
        let hint = self.numbers.hint(cx);
        let words = vec![text, label, places].into_iter().map(IntoElement::into_any_element);
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(self.sheet())
            .child(card(None, words.chain([shown.into_any_element()]).collect()))
            .child(card(None, how))
            .children(hint.map(|h| hinted("hash", theme().rose, h)))
            .child(card(None, autos))
    }
}

impl Form for Entity<CaptionForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (500.0, None)
    }
    fn verb(&self, _: &App) -> &'static str {
        "Insert"
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let (c, above) = (f.asked(cx), f.above);
        Ok(Some(Deed::change(move |s| s.insert_caption(&c, above))))
    }
    fn keep(&self, cx: &mut App) {
        let f = self.read(cx);
        let (what, label) = (f.what, f.label.read(cx).value(cx));
        if settings(cx).use_label(what, &label) {
            choose(cx, |s| _ = s.use_label(what, &label));
        }
    }
}
