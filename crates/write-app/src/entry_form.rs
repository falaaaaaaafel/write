//! The dialog for a mark that puts something into the index.
use crate::{
    act::Act,
    amount::Confirmed,
    combo::{Combo, Leaving, Picked},
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{card, line, pair, radio, segments, switch_line, text_box},
    runs,
    size::px,
    theme::{on_page, theme},
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role,
    SharedString, Subscription, Window, div, prelude::*,
};
use write_doc::{
    Entry, Pos,
    index::{IndexLine, IndexMark, Paged, Term},
    model::Props,
    rich::Rich,
};

/// What stands behind an entry.
#[derive(Clone, Copy, PartialEq)]
enum Behind {
    Page,
    Range,
    Other,
}

const BEHIND: [(&str, Behind); 3] =
    [("Current Page", Behind::Page), ("Page Range", Behind::Range), ("Cross-reference", Behind::Other)];
/// Before the name of another entry, unless something else is typed there.
const SEE: &str = "See ";

pub struct EntryForm {
    desk: Entity<Desk>,
    /// Where the mark is, if there is one already.
    at: Option<Pos>,
    /// What it said at first. What stays the same in a box keeps its look.
    begun: IndexMark,
    /// The words that are selected.
    words: Option<String>,
    main: Entity<Field>,
    below: Entity<Field>,
    key: Entity<Field>,
    see: Entity<Field>,
    around: Entity<Combo>,
    behind: Behind,
    bold: bool,
    italic: bool,
    everywhere: bool,
    /// How it will stand in the index.
    lines: Vec<IndexLine>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for EntryForm {}

impl Focusable for EntryForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.main.focus_handle(cx)
    }
}

/// The entries below the first one, as they are typed.
fn below(path: &[Term]) -> String {
    path.iter().skip(1).map(|t| t.text.text()).collect::<Vec<_>>().join(": ")
}

/// Words that lead to another entry. What comes before its name is slanted.
fn leading(text: &str) -> Rich {
    let first = text.find(' ').unwrap_or(0);
    let end = if text[first..].starts_with(" also ") { first + " also".len() } else { first };
    let slant: Props = ["i", "iCs"].map(|k| (k.to_string(), format!("<w:{k}/>"))).into_iter().collect();
    let mut out = Rich::default();
    out.add(&text[..end], &slant);
    out.add(&text[end..], &Props::default());
    out
}

impl EntryForm {
    /// For the mark at a place, or for a new one at what is selected.
    pub fn new(desk: Entity<Desk>, at: Option<Pos>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (begun, words, names) = {
            let s = desk.read(cx).session().borrow();
            let here = at.and_then(|at| s.entries_here().into_iter().find(|e| e.0 == at));
            let term = s.selected_term().filter(|_| here.is_none());
            let words = term.as_ref().map(Rich::text);
            let begun = match here {
                Some((_, Entry::Index(m))) => m,
                _ => term.map(IndexMark::of).unwrap_or_default(),
            };
            let names = s.bookmarks().into_iter().map(|b| b.name).filter(|n| !n.starts_with('_'));
            (begun, words, names.map(SharedString::from).collect::<Vec<_>>())
        };
        let first = begun.path.first();
        let boxes = [
            ("Main entry", "Cats", first.map(|t| t.text.text()).unwrap_or_default()),
            ("Subentry", "Siamese", below(&begun.path)),
            ("Sort as", "", first.and_then(|t| t.key.clone()).unwrap_or_default()),
            ("Refers to", "See Felines", begun.see.as_ref().map_or(SEE.into(), Rich::text)),
        ];
        let [main, below, key, see] = boxes.map(|(name, hint, text)| {
            cx.new(|cx| {
                let mut f = Field::new(name, hint, w, cx);
                f.set(&text, cx);
                f
            })
        });
        let around = cx.new(|cx| {
            let mut c = Combo::new("Bookmark", names, false, Leaving::Keeps, w, cx);
            c.put(begun.paged.around.clone().unwrap_or_default().into(), cx);
            c
        });
        let mut watch = vec![
            cx.subscribe(&around, |f, _, _: &Picked, cx| f.look(cx)),
            cx.subscribe(&around, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)),
        ];
        watch.extend([&main, &below, &key, &see].map(|b| {
            cx.subscribe(b, |f, _, e: &Typed, cx| match e {
                Typed::Enter(_) => cx.emit(Confirmed),
                Typed::Changed(_) => f.look(cx),
                _ => cx.notify(),
            })
        }));
        let behind = match (&begun.see, &begun.paged.around) {
            (Some(_), _) => Behind::Other,
            (_, Some(_)) => Behind::Range,
            _ => Behind::Page,
        };
        let (bold, italic) = (begun.paged.bold, begun.paged.italic);
        let (everywhere, lines) = (false, vec![]);
        let mut form = EntryForm {
            desk,
            at,
            begun,
            words,
            main,
            below,
            key,
            see,
            around,
            behind,
            bold,
            italic,
            everywhere,
            lines,
            _watch: watch,
        };
        form.look(cx);
        form
    }

    /// The mark that the form asks for now.
    fn asked(&self, cx: &App) -> IndexMark {
        let was = &self.begun;
        let typed = |f: &Entity<Field>| f.read(cx).text().trim().to_string();
        let kept = |was: Option<&Rich>, now: String, new: fn(&str) -> Rich| {
            was.filter(|w| w.text().trim() == now).cloned().unwrap_or_else(|| new(&now))
        };
        let main = kept(was.path.first().map(|t| &t.text), typed(&self.main), Rich::plain);
        let key = Some(typed(&self.key)).filter(|k| !k.is_empty());
        let now = typed(&self.below);
        let same = now == below(&was.path);
        let mut path = vec![Term { text: main, key }];
        match same {
            true => path.extend(was.path.iter().skip(1).cloned()),
            false => path.extend(now.split(':').map(str::trim).filter(|t| !t.is_empty()).map(Term::plain)),
        }
        let see = (self.behind == Behind::Other).then(|| kept(was.see.as_ref(), typed(&self.see), leading));
        let around = (self.behind == Behind::Range).then(|| self.around.read(cx).value(cx).to_string());
        let paged = match self.behind {
            Behind::Other => Paged::default(),
            _ => Paged { around: around.filter(|a| !a.is_empty()), bold: self.bold, italic: self.italic },
        };
        IndexMark { path, see, paged, open: was.open && same, kind: was.kind.clone() }
    }

    /// Looks at how it will come out.
    fn look(&mut self, cx: &mut Context<Self>) {
        let mark = self.asked(cx);
        self.lines = match mark.path[0].text.is_empty() {
            true => vec![],
            false => self.desk.read(cx).session().borrow().entry_lines(&mark, self.at),
        };
        cx.notify();
    }

    // --- Drawing --------------------------------------------------------------------------------

    fn sheet(&self) -> AnyElement {
        let faint = self.lines.is_empty();
        let own = [IndexLine::plain(1, "Cats, 1")];
        let lines = if faint { &own[..] } else { &self.lines };
        let paper = runs::sheet(13.0).size_full().overflow_hidden().p(px(12.0));
        let paper = paper.when(faint, |d| d.text_color(on_page().quiet)).child(runs::index_lines(lines, None, 13.0));
        let words = div().id("preview").role(Role::Note).aria_label(runs::told(lines)).size_full().child(paper);
        let sheet = div().h(px(112.0)).flex_none().overflow_hidden().p(px(12.0)).rounded(px(16.0));
        sheet.bg(theme().fill).child(words).into_any_element()
    }
}

impl Render for EntryForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let boxed = |name: &'static str, field: &Entity<Field>, cx: &App| {
            line(name, text_box(field, w, cx).w(px(320.0))).into_any_element()
        };
        let names = vec![
            boxed("Main entry", &self.main, cx),
            boxed("Subentry", &self.below, cx),
            boxed("Sort as", &self.key, cx),
        ];
        let switches = {
            let bold = switch_line("Bold page number", "", Some(self.bold)).on_click(cx.listener(|f, _, _, cx| {
                f.bold = !f.bold;
                f.look(cx);
            }));
            let italic =
                switch_line("Italic page number", "", Some(self.italic)).on_click(cx.listener(|f, _, _, cx| {
                    f.italic = !f.italic;
                    f.look(cx);
                }));
            pair(bold, italic).into_any_element()
        };
        let mut rest = Vec::new();
        match self.behind {
            Behind::Page => rest.push(switches),
            Behind::Range => {
                rest.push(line("Bookmark", div().w(px(220.0)).child(self.around.clone())).into_any_element());
                rest.push(switches);
            }
            Behind::Other => rest.push(boxed("Refers to", &self.see, cx)),
        }
        let at = BEHIND.iter().position(|b| b.1 == self.behind);
        let choices = BEHIND.iter().map(|(name, behind)| {
            radio(name, self.behind == *behind)
                .h(px(26.0))
                .px(px(14.0))
                .on_click(cx.listener(move |f, _, _, cx| {
                    f.behind = *behind;
                    f.look(cx);
                }))
                .child(*name)
        });
        let choices = segments("behind", at, choices.collect(), w, cx).role(Role::RadioGroup);
        rest.insert(0, line("Shows", choices.aria_label("Shows")).into_any_element());
        let all = (self.words.is_some() && self.behind == Behind::Page).then(|| {
            let meaning = "The first time that the selected words stand in each paragraph.";
            let all = switch_line("Everywhere in the document", meaning, Some(self.everywhere));
            let all = all.on_click(cx.listener(|f, _, _, cx| {
                f.everywhere = !f.everywhere;
                cx.notify();
            }));
            card(None, vec![all.into_any_element()])
        });
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(self.sheet())
            .child(card(None, names))
            .child(card(None, rest))
            .children(all)
    }
}

impl EntryForm {
    /// The words to mark wherever they are.
    fn all_of(&self) -> Option<String> {
        self.words.clone().filter(|_| self.everywhere && self.behind == Behind::Page)
    }
}

impl Form for Entity<EntryForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (520.0, None)
    }
    fn verb(&self, cx: &App) -> &'static str {
        match (self.read(cx).at, self.read(cx).all_of()) {
            (Some(_), _) => "Change",
            (_, Some(_)) => "Mark All",
            _ => "Mark",
        }
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        let mark = f.asked(cx);
        if mark.path[0].text.is_empty() {
            return Err("Type the main entry.".into());
        }
        if f.behind == Behind::Range && mark.paged.around.is_none() {
            return Err(
                "Choose the bookmark around the pages. Select the text and give it one if there is none.".into()
            );
        }
        if mark.see.as_ref().is_some_and(|s| s.is_empty() || s.text().trim() == SEE.trim()) {
            return Err("Type the entry that it refers to.".into());
        }
        let entry = Entry::Index(mark);
        Ok(Some(match f.at {
            Some(at) => Deed::change(move |s| s.change_entry(at, &entry)),
            None => Deed::Then(Act::Mark(entry, f.all_of())),
        }))
    }
}
