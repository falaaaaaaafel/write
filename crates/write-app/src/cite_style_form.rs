//! Asks for the style of the citations: which one, in which language, and in which notes.
use crate::{
    amount::Confirmed,
    combo::{Combo, Leaving, Picked},
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{button, card, line, radio, search_box, segments},
    rows::{Chose, Row, Rows},
    runs::{entries, plain, sheet, words},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, PathPromptOptions,
    Render, Role, SharedString, Subscription, Window, div, prelude::*,
};
use write_cite::{About, Shelf, Way};
use write_doc::{CiteStyle, NoteKind, StyleSample};

/// The styles that most people look for.
const COMMON: [&str; 16] = [
    "apa",
    "modern-language-association",
    "chicago-author-date",
    "chicago-notes-bibliography",
    "chicago-shortened-notes-bibliography",
    "harvard-cite-them-right",
    "ieee",
    "vancouver",
    "american-medical-association",
    "turabian-author-date",
    "turabian-notes-bibliography",
    "american-sociological-association",
    "american-political-science-association",
    "american-chemical-society",
    "nature",
    "oscola",
];

/// The languages that citations can be in.
const LANGUAGES: &[(&str, &str)] = &[
    ("af-ZA", "Afrikaans"),
    ("ar", "Arabic"),
    ("bal-PK", "Balochi"),
    ("eu", "Basque"),
    ("brh-PK", "Brahui"),
    ("bg-BG", "Bulgarian"),
    ("ca-AD", "Catalan"),
    ("zh-CN", "Chinese (Simplified)"),
    ("zh-TW", "Chinese (Traditional)"),
    ("hr-HR", "Croatian"),
    ("cs-CZ", "Czech"),
    ("da-DK", "Danish"),
    ("nl-NL", "Dutch"),
    ("en-GB", "English (UK)"),
    ("en-US", "English (US)"),
    ("et-EE", "Estonian"),
    ("fi-FI", "Finnish"),
    ("fr-CA", "French (Canada)"),
    ("fr-FR", "French"),
    ("gl-ES", "Galician"),
    ("de-AT", "German (Austria)"),
    ("de-CH", "German (Switzerland)"),
    ("de-DE", "German"),
    ("el-GR", "Greek"),
    ("he-IL", "Hebrew"),
    ("hi-IN", "Hindi"),
    ("hu-HU", "Hungarian"),
    ("hy-AM", "Armenian"),
    ("id-ID", "Indonesian"),
    ("is-IS", "Icelandic"),
    ("it-IT", "Italian"),
    ("ja-JP", "Japanese"),
    ("km-KH", "Khmer"),
    ("ko-KR", "Korean"),
    ("la", "Latin"),
    ("lv-LV", "Latvian"),
    ("lij-IT", "Ligurian"),
    ("lt-LT", "Lithuanian"),
    ("ms-MY", "Malay"),
    ("mn-MN", "Mongolian"),
    ("nb-NO", "Norwegian (Bokmål)"),
    ("nn-NO", "Norwegian (Nynorsk)"),
    ("fa-IR", "Persian"),
    ("pl-PL", "Polish"),
    ("pt-BR", "Portuguese (Brazil)"),
    ("pt-PT", "Portuguese"),
    ("pa-PK", "Punjabi"),
    ("ro-RO", "Romanian"),
    ("ru-RU", "Russian"),
    ("sr-Cyrl-RS", "Serbian (Cyrillic)"),
    ("sr-Latn-RS", "Serbian (Latin)"),
    ("sk-SK", "Slovak"),
    ("sl-SI", "Slovenian"),
    ("es-CL", "Spanish (Chile)"),
    ("es-ES", "Spanish"),
    ("es-MX", "Spanish (Mexico)"),
    ("sv-SE", "Swedish"),
    ("tl-PH", "Tagalog"),
    ("th-TH", "Thai"),
    ("tr-TR", "Turkish"),
    ("uk-UA", "Ukrainian"),
    ("vi-VN", "Vietnamese"),
    ("cy-GB", "Welsh"),
];

/// A style that can be chosen.
struct Offer {
    id: String,
    title: SharedString,
    way: Way,
    /// What it is found by, in small letters.
    says: String,
    /// It is the same as another one, under the name of a journal.
    twin: bool,
    /// It came with the document, or from a file.
    own: bool,
    /// It is one of those that most people look for.
    common: bool,
    /// The language that it is always in.
    language: Option<String>,
}

/// A style from a file that is not in the document yet.
struct Loaded {
    id: String,
    xml: String,
}

pub struct CiteStyleForm {
    desk: Entity<Desk>,
    offers: Vec<Offer>,
    /// Which of them the list shows.
    seen: Vec<usize>,
    /// The one that is chosen.
    on: Option<usize>,
    loaded: Option<Loaded>,
    /// The name of the style that the document has, if nobody knows it.
    unknown: Option<String>,
    find: Entity<Field>,
    rows: Entity<Rows>,
    language: Entity<Combo>,
    notes: NoteKind,
    sample: Option<StyleSample>,
    wrong: Option<SharedString>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for CiteStyleForm {}

impl Focusable for CiteStyleForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.find.focus_handle(cx)
    }
}

/// What a citation is like, in words.
fn way_name(way: Way) -> &'static str {
    match way {
        Way::AuthorDate => "author and year",
        Way::Author => "author and page",
        Way::Number => "numbers",
        Way::Label => "labels",
        Way::Note => "notes",
    }
}

impl Offer {
    fn own(a: About) -> Offer {
        let says = format!("{} {}", a.title, a.short.unwrap_or_default()).to_lowercase();
        Offer {
            id: a.id,
            title: a.title.into(),
            way: a.way,
            says,
            twin: false,
            own: true,
            common: true,
            language: a.language,
        }
    }
}

fn language_name(code: &str) -> SharedString {
    let known = LANGUAGES.iter().find(|l| l.0.eq_ignore_ascii_case(code));
    // “en” is “en-US”, as styles have it.
    let near = || LANGUAGES.iter().find(|l| l.0.split('-').next() == Some(code));
    known.or_else(near).map_or_else(|| code.to_string().into(), |l| l.1.into())
}

impl CiteStyleForm {
    pub fn new(desk: Entity<Desk>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = desk.read(cx).session().clone();
        let s = session.borrow();
        let now = s.cite_style_or_usual();
        let mut offers: Vec<Offer> = s.snapshot().own_cite_styles().into_iter().map(Offer::own).collect();
        let common: Vec<_> = COMMON.iter().filter_map(|n| Some(Shelf::get().find(n)?.name)).collect();
        offers.extend(Shelf::get().styles.iter().map(|k| Offer {
            id: k.id(),
            title: k.title.into(),
            way: k.way,
            says: format!("{} {} {}", k.title, k.short, k.name.replace('-', " ")).to_lowercase(),
            twin: k.parent.is_some(),
            own: false,
            common: common.contains(&k.name),
            language: None,
        }));
        let id = Shelf::get().find(&now.id).map_or(now.id.clone(), |k| k.id());
        let on = offers.iter().position(|o| o.id == now.id).or_else(|| offers.iter().position(|o| o.id == id));
        let unknown = s.unknown_cite_style();
        drop(s);
        let find = cx.new(|cx| Field::new("Find a style", "APA, IEEE, or the name of a journal", w, cx));
        let rows = cx.new(|cx| Rows::new("Styles", cx));
        let language = cx.new(|cx| {
            let mut names: Vec<SharedString> = LANGUAGES.iter().map(|l| l.1.into()).collect();
            names.sort();
            let mut c = Combo::new("Language", names, false, Leaving::Keeps, w, cx);
            c.put(language_name(&now.language), cx);
            c
        });
        let watch = vec![
            cx.subscribe(&find, |f, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                Typed::Step(down) => f.rows.update(cx, |r, cx| r.step(if *down { 1 } else { -1 }, cx)),
                Typed::Changed(_) => f.sift(cx),
                Typed::Left => cx.notify(),
            }),
            cx.subscribe(&rows, |f, rows, _: &Chose, cx| {
                f.on = rows.read(cx).chosen().map(|i| f.seen[i]);
                f.look(cx);
            }),
            cx.subscribe(&rows, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
            cx.subscribe(&language, |f, _, _: &Picked, cx| f.look(cx)),
            cx.subscribe(&language, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
        ];
        let mut form = CiteStyleForm {
            desk,
            offers,
            seen: vec![],
            on,
            loaded: None,
            unknown,
            find,
            rows,
            language,
            notes: now.notes.unwrap_or(NoteKind::Foot),
            sample: None,
            wrong: None,
            _watch: watch,
        };
        form.sift(cx);
        form
    }

    /// Lists the styles in which the words are that were typed, or else those that most people use.
    fn sift(&mut self, cx: &mut Context<Self>) {
        let text = self.find.read(cx).text().trim().to_lowercase();
        let words: Vec<&str> = text.split_whitespace().collect();
        self.seen = if words.is_empty() {
            let own = (0..self.offers.len()).filter(|i| self.offers[*i].own);
            let common = COMMON.iter().filter_map(|n| {
                let id = Shelf::get().find(n)?.id();
                self.offers.iter().position(|o| o.id == id)
            });
            let mut seen: Vec<usize> = self.on.into_iter().collect();
            for i in own.chain(common) {
                if !seen.contains(&i) {
                    seen.push(i);
                }
            }
            seen
        } else {
            let fits = |i: &usize| words.iter().all(|w| self.offers[*i].says.contains(w));
            let mut seen: Vec<usize> = (0..self.offers.len()).filter(fits).collect();
            // First those that most use and what begins with it, and styles of their own before those of single journals.
            seen.sort_by_key(|i| {
                let o = &self.offers[*i];
                (!o.common, o.twin, !o.says.starts_with(words[0]))
            });
            seen
        };
        let row = |i: &usize| {
            let o = &self.offers[*i];
            Row { text: o.title.clone(), more: way_name(o.way).into(), ..Row::default() }
        };
        let rows: Vec<Row> = self.seen.iter().map(row).collect();
        let was = self.seen.iter().position(|i| Some(*i) == self.on);
        let at = was.or_else(|| (!words.is_empty() && !rows.is_empty()).then_some(0));
        if let Some(i) = at {
            self.on = Some(self.seen[i]);
        }
        let none = format!("No style has “{}” in its name.", self.find.read(cx).text().trim());
        self.rows.update(cx, |r, cx| r.fill(rows, at, none, cx));
        self.look(cx);
    }

    /// The style as it is asked for.
    fn asked(&self, cx: &App) -> Option<CiteStyle> {
        let offer = &self.offers[self.on?];
        let name = self.language.read(cx).value(cx);
        let language = LANGUAGES.iter().find(|l| *l.1 == *name).map_or(name.to_string(), |l| l.0.into());
        let notes = (offer.way == Way::Note).then_some(self.notes);
        Some(CiteStyle { id: offer.id.clone(), language, notes })
    }

    /// The text of the file that the chosen style is from, if it is not in the document yet.
    fn own(&self) -> Option<&str> {
        let id = &self.offers[self.on?].id;
        self.loaded.as_ref().filter(|l| l.id == *id).map(|l| l.xml.as_str())
    }

    /// Looks at how it writes.
    fn look(&mut self, cx: &mut Context<Self>) {
        let session = self.desk.read(cx).session().clone();
        self.sample = self.asked(cx).and_then(|a| session.borrow().try_cite_style(&a, self.own()));
        if let Some(o) = self.on.map(|i| &mut self.offers[i])
            && o.language.is_none()
        {
            o.language = Shelf::get().style(&o.id).and_then(|s| s.about().language);
        }
        cx.notify();
    }

    fn load(&mut self, xml: String, cx: &mut Context<Self>) {
        match Shelf::get().read_own(&xml) {
            Ok((about, _)) => {
                self.wrong = None;
                self.loaded = Some(Loaded { id: about.id.clone(), xml });
                self.offers.retain(|o| o.id != about.id);
                self.offers.insert(0, Offer::own(about));
                self.on = Some(0);
                self.find.update(cx, |f, cx| f.set("", cx));
                self.sift(cx);
            }
            Err(e) => self.tell(format!("This file has no citation style that Write can read: {e}."), cx),
        }
    }

    fn tell(&mut self, text: String, cx: &mut Context<Self>) {
        self.wrong = Some(text.into());
        cx.notify();
    }

    fn ask_for_file(&mut self, cx: &mut Context<Self>) {
        let wants = PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Load".into()) };
        let answer = cx.prompt_for_paths(wants);
        cx.spawn(async move |me, cx| {
            let answer = answer.await;
            let _ = me.update(cx, |me, cx| match answer {
                Ok(Ok(Some(paths))) => match paths.first().map(std::fs::read) {
                    Some(Ok(file)) => me.load(String::from_utf8_lossy(&file).into_owned(), cx),
                    Some(Err(e)) => me.tell(format!("The file could not be read: {e}."), cx),
                    None => {}
                },
                Ok(Err(e)) => {
                    log::error!("no window for choosing a file: {e:#}");
                    me.tell("The window for choosing a file could not be shown.".into(), cx);
                }
                _ => {}
            });
        })
        .detach();
    }

    // --- Drawing --------------------------------------------------------------------------------

    /// How the style writes a citation and a list.
    fn preview(&self) -> AnyElement {
        let t = theme();
        let paper = sheet(12.5).id("sample").role(Role::Note).debug_selector(|| "sample".into());
        let paper = paper.w_full().h(px(196.0)).overflow_hidden().p(px(14.0)).rounded(px(16.0));
        let Some(s) = &self.sample else {
            return paper
                .child(div().text_color(t.quiet).child("Choose a style to see how it writes."))
                .into_any_element();
        };
        let citation = plain(&s.citation);
        let list = s.entries.iter().map(|e| plain(e)).collect::<Vec<_>>().join("\n");
        paper
            .aria_label(format!("{citation}\n{list}"))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(div().w_full().child(words(&s.citation)))
            .child(div().h(px(1.0)).w(px(60.0)).flex_none().bg(crate::theme::on_page().line))
            .child(entries(&s.entries, 12.5))
            .into_any_element()
    }
}

impl Render for CiteStyleForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let quiet = || div().px(px(14.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(t.quiet);
        let load =
            button("Load Style File…", false).h(px(30.0)).on_click(cx.listener(|f, _, _, cx| f.ask_for_file(cx)));
        let offer = self.on.map(|i| &self.offers[i]);
        let mut lines = vec![match offer.and_then(|o| o.language.as_deref()) {
            Some(own) => line("Language", div().pr(px(8.0)).text_color(t.quiet).child(language_name(own))),
            None => line("Language", div().w(px(240.0)).child(self.language.clone())),
        }];
        if offer.is_some_and(|o| o.way == Way::Note) {
            let names = [("Footnotes", NoteKind::Foot), ("Endnotes", NoteKind::End)];
            let parts = names.into_iter().map(|(name, kind)| {
                radio(name, self.notes == kind).h(px(26.0)).px(px(14.0)).child(name).on_click(cx.listener(
                    move |f, _, _, cx| {
                        f.notes = kind;
                        f.look(cx);
                    },
                ))
            });
            let on = usize::from(self.notes == NoteKind::End);
            let parts = segments("cite-notes", Some(on), parts.collect(), w, cx);
            lines.push(line("Citations in", parts.role(Role::RadioGroup).aria_label("Citations in")));
        }
        let unknown = self.unknown.as_ref().map(|name| {
            quiet().id("unknown").role(Role::Note).child(format!(
                "This document asks for the style “{name}”, which Write does not have. Its citations stay as they are \
                 until you choose another one here, or load the file of that style."
            ))
        });
        let wrong = self.wrong.clone().map(|text| {
            let line = div().id("told").role(Role::Alert).aria_label(text.clone()).debug_selector(|| "told".into());
            line.px(px(14.0)).text_color(t.danger).child(text)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .children(unknown)
            .child(div().flex().gap(px(8.0)).child(search_box(&self.find, w, cx).flex_1()).child(load))
            .child(div().h(px(174.0)).child(self.rows.clone()))
            .children(wrong)
            .child(self.preview())
            .child(card(None, lines.into_iter().map(IntoElement::into_any_element).collect()))
    }
}

impl Form for Entity<CiteStyleForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (600.0, None)
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let Some(style) = f.asked(cx) else { return Err("Choose a style.".into()) };
        if let Some(xml) = f.own().map(str::to_string) {
            return Ok(Some(Deed::change(move |s| {
                s.use_own_cite_style(&xml, &style.language)?;
                s.set_cite_style(&style)
            })));
        }
        // Without a choice of the writer's own, the document keeps none.
        if f.desk.read(cx).session().borrow().cite_style().as_ref() == Some(&style) {
            return Ok(None);
        }
        Ok(Some(Deed::change(move |s| s.set_cite_style(&style))))
    }
}
