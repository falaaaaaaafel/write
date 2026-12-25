//! The tab with the tables of contents and the captions, the lists that belong to it, and small pictures of how
//! such a table will look.
use crate::{
    act::{Act, Drop},
    citations::citation_menu,
    kit::{big, group, line, low, radio, segments, shelf, small, stack},
    marking::mark_menu,
    notes::note_menu,
    popup::{Item, Pick},
    runs::filling,
    size::px,
    theme::{on_page, theme},
    window::Shell,
};
use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, Role, Window, div, prelude::*};
use std::rc::Rc;
use write_doc::Contents;
use write_session::{Listed, Session};

const LEADERS: [(&str, Option<char>); 5] =
    [("Nothing", None), ("Dots", Some('.')), ("Dashes", Some('-')), ("Line", Some('_')), ("Middle Dots", Some('·'))];
/// How many levels the tables have that are one press away.
const USUAL: usize = 3;
/// The levels that text can get from the list.
const LEVELS: [&str; 3] = ["Level 1", "Level 2", "Level 3"];

impl Shell {
    pub(crate) fn references_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let here = self.session(cx, |s| (s.contents_here().is_some(), s.captioned().is_some(), s.takes_contents()));
        let (inside, captions, takes) = here.unwrap_or_default();
        shelf()
            .child(group(
                "Table of Contents",
                div()
                    .flex()
                    .gap(px(2.0))
                    .child(self.opener_if(takes || inside, "list-dashes", t.blue, Drop::Contents))
                    .child(stack().child(self.low_opener("text-h", t.blue, Drop::ContentsLevel, takes)).child(low(
                        "arrows-clockwise",
                        t.green,
                        "Update Table",
                        Act::UpdateList,
                        inside,
                    ))),
            ))
            .child(self.footnotes(cx))
            .child(self.citations(cx))
            .child(group(
                "Captions",
                div()
                    .flex()
                    .gap(px(2.0))
                    .child(big("subtitles", t.amber, "Insert Caption…", Act::Caption, captions))
                    .child(stack().child(low("images", t.amber, "Table of Figures…", Act::Figures, takes)).child(low(
                        "arrow-bend-up-right",
                        t.violet,
                        "Cross-reference…",
                        Act::CrossReference,
                        true,
                    ))),
            ))
            .child(self.index_group(cx))
            .child(self.authorities_group(cx))
            .into_any_element()
    }

    /// The buttons of the tab to insert things that are about places in the text.
    pub(crate) fn links(&self) -> impl IntoElement {
        let t = theme();
        let others = div()
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(2.0))
            .child(small("bookmark-simple", t.violet, "Bookmark…", Act::Bookmark, true))
            .child(small("arrow-bend-up-right", t.violet, "Cross-reference…", Act::CrossReference, true));
        let link = big("link", t.violet, "Link…", Act::Link, true);
        group("Links", div().flex().gap(px(2.0)).child(link).child(others))
    }
}

/// The tables that can be put in, as they would look with the headings that there are.
pub fn contents_items(s: &Session) -> Vec<Item> {
    let t = theme();
    let inside = s.contents_here().is_some();
    let usual = Contents::headings(USUAL);
    let lines: Rc<[Listed]> = s.listed(&usual, 5).into();
    let pick = |name: &'static str, titled: bool| {
        let (lines, c) = (lines.clone(), usual.clone());
        let face = move || {
            let sheet = div().size_full().p(px(8.0)).overflow_hidden();
            sheet.child(table_face(&lines, &c, titled.then_some("Contents"), 8.5)).into_any_element()
        };
        Pick { name: name.into(), face: Rc::new(face), act: Act::Contents(USUAL, titled), more: None, on: false }
    };
    let mut items = Vec::new();
    if !inside {
        let picks = vec![pick("Contents with a Title", true), pick("Contents without a Title", false)];
        items.extend([Item::Head("Headings of Levels 1 to 3"), Item::Grid(2, (196.0, 112.0), 8.0, picks), Item::Line]);
    }
    let own = "Custom Table of Contents…";
    items.push(match inside {
        true => Item::act("sliders-horizontal", t.blue, "Change This Table…", Act::ChangeContents, true),
        false => Item::act("sliders-horizontal", t.blue, own, Act::MoreContents, true),
    });
    if inside {
        items.push(Item::act("trash", t.rose, "Remove This Table", Act::RemoveList, true));
    }
    items
}

/// The levels that the selected paragraphs can have in tables of contents.
pub fn level_items(s: &Session) -> Vec<Item> {
    let now = s.look().para(|p| p.outline.map(|l| l + 1));
    let pick = |level: Option<usize>, name: &'static str| {
        let face = move || {
            let step = level.map_or(0.0, |l| (l - 1) as f32 * 14.0);
            let strong = level == Some(1);
            div().pl(px(step)).when(strong, |d| d.font_weight(FontWeight::SEMIBOLD)).child(name).into_any_element()
        };
        let on = now == Some(level);
        Item::Row(Pick { name: name.into(), face: Rc::new(face), act: Act::ContentsLevel(level), more: None, on })
    };
    let levels = LEVELS.iter().enumerate().map(|(i, name)| pick(Some(i + 1), name));
    [Item::Head("In Tables of Contents"), pick(None, "Not Shown"), Item::Line].into_iter().chain(levels).collect()
}

/// What can be done with the note, the marks, the list and the link at the caret.
pub fn reference_menu(s: &Session) -> Vec<Item> {
    let t = theme();
    let mut items = citation_menu(s);
    items.extend(note_menu(s));
    items.extend(mark_menu(s));
    match s.link_here() {
        Some(_) => items.extend([
            Item::act("arrow-square-out", t.violet, "Open Link", Act::OpenLink, true),
            Item::act("link", t.violet, "Edit Link…", Act::Link, true),
            Item::act("link-break", t.rose, "Remove Link", Act::RemoveLink, true),
        ]),
        None => items.push(Item::act("link", t.violet, "Link…", Act::Link, true)),
    }
    items.push(Item::Line);
    items
}

/// Lines for a table that would have none yet.
fn samples(c: &Contents) -> Vec<Listed> {
    let line = |level: usize, text: String| Listed { level, text, page: Some(level.to_string()) };
    if let Some(label) = &c.plan.captions {
        let label = label.replace('_', " ");
        return (1..=3)
            .map(|n| {
                let text =
                    if c.plan.bare { "Text of the caption".into() } else { format!("{label} {n} Text of the caption") };
                Listed { level: 1, ..line(n, text) }
            })
            .collect();
    }
    let levels = c.plan.headings.clone().unwrap_or(1..=1);
    let pages = |l: &usize| !c.plan.pageless.as_ref().is_some_and(|p| p.contains(l));
    let all = levels.map(|l| Listed { page: pages(&l).then(|| l.to_string()), ..line(l, format!("Heading {l}")) });
    all.take(5).collect()
}

/// A line of a dialog to choose what fills the space before the pages of a list.
pub fn leaders<T: 'static>(
    now: Option<char>,
    take: fn(&mut T, Option<char>, &mut Context<T>),
    w: &mut Window,
    cx: &mut Context<T>,
) -> Div {
    let at = LEADERS.iter().position(|l| l.1 == now);
    // Those that Write makes. The last is there for a list that has it already.
    let count = if at == Some(4) { 5 } else { 4 };
    let all = LEADERS[..count].iter().map(|(name, sign)| {
        radio(name, now == *sign)
            .h(px(26.0))
            .px(px(11.0))
            .on_click(cx.listener(move |f, _, _, cx| take(f, *sign, cx)))
            .child(*name)
    });
    let all = segments("leaders", at, all.collect(), w, cx).role(Role::RadioGroup);
    line("Fill the space with", all.aria_label("Fill the space before pages with"))
}

/// The first lines of a table as they will be on the page, with letters of a size. It is as wide as it may be.
pub fn table_face(lines: &[Listed], c: &Contents, title: Option<&'static str>, size: f32) -> Div {
    let t = on_page();
    let faint = lines.is_empty();
    let own = if faint { samples(c) } else { vec![] };
    let lines = if faint { &own } else { lines };
    let row = |l: &Listed| {
        let top = l.level == 1 && !c.plan.of_figures;
        let text = div().min_w_0().truncate().child(l.text.clone());
        let page = l.page.clone().filter(|p| !p.is_empty());
        let row = div()
            .flex()
            .w_full()
            .whitespace_nowrap()
            .pl(px((l.level - 1) as f32 * size))
            .when(top, |d| d.font_weight(FontWeight::SEMIBOLD))
            .child(text);
        match (page, &c.plan.between) {
            (None, _) => row,
            (Some(page), Some(between)) => row.child(div().flex_none().child(format!("{between}{page}"))),
            (Some(page), None) => row
                .child(div().flex_1().min_w(px(8.0)).h_full().overflow_hidden().pl(px(3.0)).child(filling(c.leader)))
                .child(div().flex_none().pl(px(3.0)).child(page)),
        }
    };
    let title = title.map(|name| {
        div()
            .pb(px(size * 0.4))
            .text_size(px(size * 1.25))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(t.accent)
            .child(name)
    });
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(6.0))
        .bg(t.paper)
        .p(px(size))
        .text_size(px(size))
        .line_height(px(size * 1.6))
        .text_color(if faint { t.quiet } else { t.text })
        .children(title)
        .children(lines.iter().map(row))
}
