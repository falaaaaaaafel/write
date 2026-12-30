//! The language that text is in, and whether it is checked.
use crate::{
    amount::Confirmed,
    choices::{choose, settings},
    desk::Desk,
    dialog::{Deed, Form},
    kit::{card, switch_line},
    rows::{Row, Rows},
    size::px,
    theme::theme,
};
use gpui::{
    AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString,
    Subscription, Window, div, prelude::*,
};
use write_doc::CharChange;
use write_session::{Language, Reading};

/// Languages with the names that a document has for them: first those with a dictionary. What a run says about its
/// language is not about letters as in Arabic or Chinese, so those are not here.
const NAMES: [(&str, &str); 47] = [
    ("Indonesian", "id-ID"),
    ("English (United States)", "en-US"),
    ("English (United Kingdom)", "en-GB"),
    ("English (Australia)", "en-AU"),
    ("Afrikaans", "af-ZA"),
    ("Albanian", "sq-AL"),
    ("Basque", "eu-ES"),
    ("Bulgarian", "bg-BG"),
    ("Catalan", "ca-ES"),
    ("Croatian", "hr-HR"),
    ("Czech", "cs-CZ"),
    ("Danish", "da-DK"),
    ("Dutch", "nl-NL"),
    ("Estonian", "et-EE"),
    ("Filipino", "fil-PH"),
    ("Finnish", "fi-FI"),
    ("French (Canada)", "fr-CA"),
    ("French (France)", "fr-FR"),
    ("German (Germany)", "de-DE"),
    ("German (Switzerland)", "de-CH"),
    ("Greek", "el-GR"),
    ("Hungarian", "hu-HU"),
    ("Icelandic", "is-IS"),
    ("Irish", "ga-IE"),
    ("Italian", "it-IT"),
    ("Javanese", "jv-Latn-ID"),
    ("Latin", "la-VA"),
    ("Latvian", "lv-LV"),
    ("Lithuanian", "lt-LT"),
    ("Malay", "ms-MY"),
    ("Norwegian (Bokmål)", "nb-NO"),
    ("Polish", "pl-PL"),
    ("Portuguese (Brazil)", "pt-BR"),
    ("Portuguese (Portugal)", "pt-PT"),
    ("Romanian", "ro-RO"),
    ("Russian", "ru-RU"),
    ("Slovak", "sk-SK"),
    ("Slovenian", "sl-SI"),
    ("Spanish (Mexico)", "es-MX"),
    ("Spanish (Spain)", "es-ES"),
    ("Sundanese", "su-Latn-ID"),
    ("Swahili", "sw-KE"),
    ("Swedish", "sv-SE"),
    ("Turkish", "tr-TR"),
    ("Ukrainian", "uk-UA"),
    ("Vietnamese", "vi-VN"),
    ("Welsh", "cy-GB"),
];

pub struct LanguageForm {
    rows: Entity<Rows>,
    tags: Vec<SharedString>,
    was: Reading,
    /// Whether any text is selected.
    some: bool,
    skip: Option<bool>,
    guess: bool,
    _watch: Subscription,
}

impl EventEmitter<Confirmed> for LanguageForm {}

impl Focusable for LanguageForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.rows.focus_handle(cx)
    }
}

impl LanguageForm {
    pub fn new(desk: &Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let (was, some) = {
            let s = desk.read(cx).session().borrow();
            (s.reading(), s.any_selected())
        };
        let mut all: Vec<(SharedString, SharedString)> =
            NAMES.iter().map(|(n, t)| ((*n).into(), (*t).into())).collect();
        // One that is not in the list goes by its tag.
        if let Some(tag) = was.language.as_deref().filter(|t| !NAMES.iter().any(|n| n.1.eq_ignore_ascii_case(t))) {
            all.insert(0, (tag.to_string().into(), tag.to_string().into()));
        }
        let now = was.language.as_deref();
        let on = now.and_then(|now| all.iter().position(|l| l.1.eq_ignore_ascii_case(now)));
        let row = |(name, tag): &(SharedString, SharedString)| {
            let known = Language::of(tag).is_some();
            let icon = if known { ("book-bookmark", theme().blue) } else { ("translate", theme().quiet) };
            let more = if known { "Dictionary" } else { "No dictionary" };
            Row { text: name.clone(), icon: Some(icon), more: more.into(), ..Row::default() }
        };
        let lines = all.iter().map(row).collect();
        let rows = cx.new(|cx| {
            let mut r = Rows::new("Languages", cx);
            r.fill(lines, on, "", cx);
            r
        });
        let watch = cx.subscribe(&rows, |_, _, _: &Confirmed, cx| cx.emit(Confirmed));
        let tags = all.into_iter().map(|l| l.1).collect();
        LanguageForm { rows, tags, some, skip: was.skip, was, guess: settings(cx).checking.guess, _watch: watch }
    }

    fn changes(&self, cx: &App) -> Vec<CharChange> {
        let tag = self.rows.read(cx).chosen().map(|i| self.tags[i].clone());
        let same = |t: &SharedString| self.was.language.as_deref().is_some_and(|l| l.eq_ignore_ascii_case(t));
        let language = tag.filter(|t| !same(t)).map(|t| CharChange::Language((*t).into()));
        let skip = self.skip.filter(|_| self.skip != self.was.skip).map(CharChange::Unchecked);
        language.into_iter().chain(skip).collect()
    }
}

impl Render for LanguageForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if self.some { "Selected text" } else { "The word at the caret, or what you type next" };
        let check = switch_line("Check spelling", "", self.skip.map(|s| !s));
        let check = check.on_click(cx.listener(|f, _, _, cx| {
            f.skip = Some(f.skip == Some(false));
            cx.notify();
        }));
        let meaning = "For all documents: text that is plainly in another language is read in that one.";
        let guess = switch_line("Detect the language", meaning, Some(self.guess));
        let guess = guess.on_click(cx.listener(|f, _, _, cx| {
            f.guess = !f.guess;
            cx.notify();
        }));
        let quiet = div().px(px(14.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(theme().quiet).child(title);
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(div().flex().flex_col().gap(px(6.0)).child(quiet).child(div().h(px(236.0)).child(self.rows.clone())))
            .child(card(None, vec![check.into_any_element(), guess.into_any_element()]))
    }
}

impl Form for Entity<LanguageForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (440.0, None)
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let changes = self.read(cx).changes(cx);
        Ok((!changes.is_empty()).then(|| Deed::change(move |s| s.format_all(&changes))))
    }
    fn keep(&self, cx: &mut App) {
        let guess = self.read(cx).guess;
        if settings(cx).checking.guess != guess {
            choose(cx, |s| s.checking.guess = guess);
        }
    }
}
