//! The Home tab: how letters, paragraphs and lists look, styles, and finding text.
use crate::{
    act::{Act, Do, Drop},
    appearance::appearance_items,
    assets::known_as,
    borders::{EDGES, Pen, alike, border_items, frames, turn},
    choices::settings,
    citations::{bibliography_items, zotero_items},
    combo::{Combo, Face, Leaving, Picked},
    desk::Desk,
    field::{Field, Typed},
    kit::{bare, big, group, group_with, icon, low, mark, press, shelf, small, split, unfolder},
    notes::{convert_items, next_items},
    paint::stroke,
    picture_tab::picture_items,
    popup::{Item, Menu, Pick, Picture},
    references::{contents_items, level_items},
    ribbon::room,
    size::px,
    spelling::mark_items,
    theme::{color, theme, window_color},
    window::Shell,
};
use gpui::{
    AnyElement, App, Bounds, Context, Div, Entity, FontWeight, Hsla, IntoElement, MouseButton, Pixels, SharedString,
    Window, canvas, div, prelude::*,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};
use write_doc::{
    CharChange, Edge, ParaChange, SIZE_RANGE, SIZES,
    format::{Align, Baseline, CharFormat, HIGHLIGHTS, LineHeight, LineStyle, Rgb, StyleKind},
    levels::{CHAPTERS, chapters},
    lists::{BULLETS, ListKind, NUMBERS, OUTLINES},
    numbering::number,
    table::TableChange,
    theme::Paint,
};
use write_layout::fonts::{SIGNS, symbol};
use write_session::{Case, Chapters, Session, StyleChoice, Toggle};

/// Where the buttons with a list are in the window.
pub(crate) type Spots = Rc<RefCell<HashMap<Drop, Bounds<Pixels>>>>;

/// What the boxes and buttons of the tab remember.
pub(crate) struct Home {
    pub font: Entity<Combo>,
    pub size: Entity<Combo>,
    pub hex: Entity<Field>,
    pub spots: Spots,
    /// What the buttons with a list give when they are pressed themselves.
    pub color: Option<Paint>,
    pub highlight: Option<&'static str>,
    pub bullet: ListKind,
    pub number: ListKind,
    pub ground: Option<Paint>,
    pub edge: Edge,
    /// What the lines look like that the lists of borders draw.
    pub pen: Pen,
}

/// The kinds of lines below letters: by name, by the short one that a list of them has, and in the file.
pub(crate) const UNDERLINES: [(&str, &str, &str); 8] = [
    ("Underline", "Single", "single"),
    ("Words Only", "Words only", "words"),
    ("Double Underline", "Double", "double"),
    ("Thick Underline", "Thick", "thick"),
    ("Dotted Underline", "Dotted", "dotted"),
    ("Dashed Underline", "Dashed", "dash"),
    ("Dot-Dash Underline", "Dot-dash", "dotDash"),
    ("Wave Underline", "Wave", "wave"),
];

/// The least width of a style in the ribbon.
const CARD: f32 = 80.0;

/// The ten colours that Word offers below those of the theme.
pub(crate) const STANDARD: [(&str, Rgb); 10] = [
    ("Dark Red", Rgb(0xC0, 0x00, 0x00)),
    ("Red", Rgb(0xFF, 0x00, 0x00)),
    ("Orange", Rgb(0xFF, 0xC0, 0x00)),
    ("Yellow", Rgb(0xFF, 0xFF, 0x00)),
    ("Light Green", Rgb(0x92, 0xD0, 0x50)),
    ("Green", Rgb(0x00, 0xB0, 0x50)),
    ("Light Blue", Rgb(0x00, 0xB0, 0xF0)),
    ("Blue", Rgb(0x00, 0x70, 0xC0)),
    ("Dark Blue", Rgb(0x00, 0x20, 0x60)),
    ("Purple", Rgb(0x70, 0x30, 0xA0)),
];

pub(crate) const RED: Rgb = STANDARD[1].1;
const GRAY: Rgb = Rgb(0xD9, 0xD9, 0xD9);

/// The ways to write letters, each in its own.
const CASES: [(&str, Case); 5] = [
    ("Sentence case.", Case::Sentence),
    ("lowercase", Case::Lower),
    ("UPPERCASE", Case::Upper),
    ("Capitalize Each Word", Case::Words),
    ("tOGGLE cASE", Case::Swap),
];

/// A size as people write it.
pub(crate) fn size_name(size: f32) -> String {
    let s = format!("{size:.1}");
    s.strip_suffix(".0").map(String::from).unwrap_or(s)
}

/// A size that was typed, to the half point that files can hold.
pub(crate) fn read_size(text: &str) -> Option<f32> {
    let n: f32 = text.trim().trim_end_matches("pt").trim().replace(',', ".").parse().ok()?;
    let n = (n * 2.0).round() / 2.0;
    (SIZE_RANGE.0..=SIZE_RANGE.1).contains(&n).then_some(n)
}

/// Says that what stands in a box for a size is none.
pub(crate) fn wrong_size(name: &str) -> String {
    format!("“{name}” must be from {} to {}.", SIZE_RANGE.0, SIZE_RANGE.1)
}

/// The name of a style as it is shown. Files write those that every document has in small letters.
pub(crate) fn style_name(name: &str) -> SharedString {
    if let Some(rest) = name.strip_prefix("toc ") {
        return format!("TOC {rest}").into();
    }
    let mut c = name.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default().into()
}

/// The name of a highlight colour in words.
fn apart(name: &str) -> SharedString {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_uppercase() {
            out.push(' ');
        }
        out.push(c);
    }
    style_name(&out)
}

/// The name under which the window system finds a typeface for this font.
pub(crate) fn typeface(s: &Session, font: &str) -> Option<SharedString> {
    // The stand-in for fonts of signs has no letters worth reading.
    let family = s.fonts().drawn_with(font).filter(|f| *f != SIGNS)?;
    Some(known_as(family).to_string().into())
}

/// The fonts that a document can use, and how to write their names in them.
pub(crate) fn font_choices(desk: &Entity<Desk>, cx: &App) -> (Rc<[SharedString]>, Face) {
    let session = desk.read(cx).session().clone();
    let names = session.borrow().fonts().families().into_iter().map(Into::into).collect();
    (names, Rc::new(move |name: &str| typeface(&session.borrow(), name)))
}

/// Text that looks like a style.
pub(crate) fn dressed(f: &CharFormat, face: Option<SharedString>, size: f32) -> Div {
    div()
        .when_some(face, |d, face| d.font_family(face))
        .text_size(px(size))
        .line_height(px(size * 1.3))
        .text_color(f.color.map_or(theme().text, window_color))
        .when(f.bold, |d| d.font_weight(FontWeight::BOLD))
        .when(f.italic, |d| d.italic())
        .when(f.underline.is_some(), |d| d.underline())
        .when(f.strike, |d| d.line_through())
        .when_some(f.highlight.or(f.shade), |d, c| d.bg(window_color(c)))
        .whitespace_nowrap()
}

fn sample(c: &StyleChoice) -> &'static str {
    match (&*c.draft.name.to_lowercase(), c.draft.kind) {
        ("title", _) => "Title",
        ("subtitle", _) => "Subtitle",
        ("quote" | "intense quote", _) => "Quotation",
        (_, StyleKind::Character) => "Letters",
        _ if c.para.outline.is_some() => "Heading",
        _ => "Body text",
    }
}

/// A picture of a list: what stands in front, and lines for the text.
fn list_face(signs: Vec<(f32, AnyElement)>) -> AnyElement {
    let t = theme();
    let row = |(inset, sign): (f32, AnyElement)| {
        div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .pl(px(inset))
            .h(px(18.0))
            .child(sign)
            .child(div().flex_1().h(px(3.0)).rounded(px(1.5)).bg(t.edge))
    };
    div().size_full().px(px(8.0)).flex().flex_col().justify_center().children(signs.into_iter().map(row)).into_any()
}

/// The ways to number chapters, each with the first of its levels.
fn chapter_items(s: &Session) -> Vec<Item> {
    let t = theme();
    let now = s.chapters();
    let pick = |n: usize| {
        let levels = chapters(n);
        // What the first of each level reads.
        let label = |l: usize| {
            let of = |k: usize| number(1, if levels[l].legal && k < l { "decimal" } else { &levels[k].format });
            (0..=l).fold(levels[l].text.clone(), |t, k| t.replace(&format!("%{}", k + 1), &of(k)))
        };
        let labels = [0, 1, 2].map(label);
        let name = format!("Chapters {}, {}", labels[0], labels[1]);
        let face: Picture = Rc::new(move || {
            let row =
                |(l, label): (usize, &String)| (l as f32 * 7.0, div().flex_none().child(label.clone()).into_any());
            list_face(labels.iter().enumerate().map(row).collect())
        });
        Pick { more: None, name: name.into(), act: Act::Chapters(Some(n)), on: now == Chapters::Scheme(n), face }
    };
    vec![
        Item::Head("Chapter Numbers"),
        Item::Grid(3, (98.0, 66.0), 6.0, (0..CHAPTERS).map(pick).collect()),
        Item::act("x", t.quiet, "No Chapter Numbers", Act::Chapters(None), now != Chapters::None),
        Item::act("sliders-horizontal", t.green, "Customize Chapter Numbers…", Act::ChapterLevels, true),
    ]
}

/// The sign of a bullet as it is drawn.
fn bullet(font: &str, sign: &str) -> Div {
    let known: Option<String> = sign.chars().map(|c| symbol(font, c)).collect();
    let d = div().text_size(px(15.0));
    match known {
        Some(s) => d.font_family(SIGNS).child(s),
        None => d.child(sign.to_string()),
    }
}

pub(crate) fn swatch(c: Option<Rgb>) -> Div {
    let t = theme();
    div().rounded(px(5.0)).border_1().border_color(t.rim).bg(c.map_or(t.surface, color))
}

/// What the tab has room for in this window. Each has less than the one before it.
#[derive(Clone, Copy, PartialEq)]
enum Fits {
    /// Names next to all of the small pictures.
    All,
    /// Only next to those for finding.
    Editing,
    /// The large button to paste is all that has a name.
    Paste,
    /// Nothing has, and the pictures are closer together.
    Pictures,
}

/// How wide the tab is in each way without its cards for styles, and how many of those there have to be.
const WAYS: [(Fits, f32, usize); 3] = [(Fits::All, 1177.0, 5), (Fits::Editing, 1053.0, 3), (Fits::Paste, 980.0, 2)];

impl Home {
    pub fn new(w: &mut Window, cx: &mut Context<Shell>) -> Home {
        let sizes = SIZES.iter().map(|s| size_name(*s).into()).collect();
        let font = cx.new(|cx| Combo::new("Font", vec![], true, Leaving::Forgets, w, cx));
        let size = cx.new(|cx| Combo::new("Font Size", sizes, true, Leaving::Forgets, w, cx));
        let hex = cx.new(|cx| Field::new("Color code", "1F3FA8", w, cx));
        cx.subscribe_in(&font, w, |me, _, Picked(name), w, cx| {
            me.run(&Do(Act::Letters(CharChange::Font(name.to_string().into()))), w, cx);
        })
        .detach();
        cx.subscribe_in(&size, w, |me, _, Picked(text), w, cx| match read_size(text) {
            Some(size) => me.run(&Do(Act::Letters(CharChange::Size(size))), w, cx),
            None => me.leave(w, cx),
        })
        .detach();
        cx.subscribe_in(&hex, w, |me, f, e: &Typed, w, cx| {
            let of = me.menu.as_ref().and_then(|m| m.of);
            if let (Typed::Enter(_), Some(of), Some(c)) = (e, of, Rgb::hex(f.read(cx).text().trim())) {
                me.run(&Do(painted(of, Some(Paint::plain(c)))), w, cx);
            }
        })
        .detach();
        Home {
            font,
            size,
            hex,
            spots: Spots::default(),
            color: Some(Paint::plain(RED)),
            highlight: Some("yellow"),
            bullet: ListKind::bullet(0),
            number: ListKind::number(0),
            ground: Some(Paint::plain(GRAY)),
            edge: Edge::Bottom,
            pen: Pen::default(),
        }
    }

    /// Offers the fonts that this document can use.
    pub fn offer_fonts(&self, desk: &Entity<Desk>, cx: &mut Context<Shell>) {
        let (names, face) = font_choices(desk, cx);
        self.font.update(cx, |c, _| c.offer(names, Some(face)));
    }
}

impl Shell {
    pub(crate) fn home_tab(&self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let Some((desk, _)) = &self.desk else { return div().into_any_element() };
        let session = desk.read(cx).session().clone();
        let s = session.borrow();
        let look = s.look();

        // Wide windows show names next to small pictures, and more of the styles.
        let room = room(w);
        let (fits, cards) = WAYS
            .iter()
            .find_map(|(fits, rest, least)| {
                let cards = ((room - rest) / (CARD + 6.0)).floor().max(0.0) as usize;
                (cards >= *least).then_some((*fits, cards))
            })
            .unwrap_or((if room >= 1029.0 { Fits::Paste } else { Fits::Pictures }, 0));

        let column = || div().flex().flex_col().justify_center();
        let undo = column()
            .gap(px(4.0))
            .child(bare("arrow-u-up-left", t.text, "Undo", Act::Undo, s.can_undo()))
            .child(bare("arrow-u-up-right", t.text, "Redo", Act::Redo, s.can_redo()));
        let some = s.any_selected();
        let clip = |image, name, act, on| match fits {
            Fits::All => small(image, t.blue, name, act, on).h(px(24.0)),
            Fits::Pictures => bare(image, t.blue, name, act, on),
            _ => bare(image, t.blue, name, act, on).h(px(24.0)),
        };
        let painting = desk.read(cx).painting();
        let painter = clip("paint-roller", "Format Painter", Act::PaintLook(false), true)
            .aria_toggled(painting.into())
            .when(painting, |d| d.bg(t.chosen))
            // Pressed twice, it goes on.
            .on_click(|e, w, cx| {
                if e.click_count() == 2 {
                    w.dispatch_action(Box::new(Do(Act::PaintLook(true))), cx);
                }
            });
        let (cut, copy) = (clip("scissors", "Cut", Act::Cut, some), clip("copy", "Copy", Act::Copy, some));
        let clipboard = if fits == Fits::Pictures {
            let paste = clip("clipboard", "Paste", Act::Paste, true);
            let side = |a, b| column().gap(px(4.0)).child(a).child(b);
            div().flex().gap(px(2.0)).child(side(paste, cut)).child(side(copy, painter))
        } else {
            let paste = big("clipboard", t.blue, "Paste", Act::Paste, true);
            let rest = column().items_start().child(cut).child(copy).child(painter);
            div().flex().items_center().gap(px(4.0)).child(paste).child(rest)
        };

        let (between, wide) = if fits == Fits::Pictures { (0.0, 128.0) } else { (2.0, 148.0) };
        let row = || div().flex().items_center().gap(px(between));
        let on = |t: Toggle| look.has(t);
        let turn = |image, name, what| mark(image, t.text, name, Act::Turn(what), on(what));
        let step = |name: &'static str, up: bool| {
            let caret = icon(if up { "caret-up" } else { "caret-down" }, 9.0, t.accent);
            press(name, name, Act::Letters(CharChange::Grow(up)), true)
                .size(px(30.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .hover(|s| s.bg(t.hover))
                .active(|s| s.bg(t.press))
                .child(div().text_size(px(if up { 17.0 } else { 14.0 })).font_weight(FontWeight::MEDIUM).child("A"))
                .child(div().mb(px(8.0)).child(caret))
        };
        let split = |what: Drop, main: gpui::Stateful<Div>| {
            split(what, main, &self.home.spots, self.menu.as_ref().is_some_and(|m| m.of == Some(what)))
        };
        // Below the picture stands the colour that the button gives.
        let ink = |image, tone, name: &'static str, act, c: Option<Rgb>| {
            mark(image, tone, name, act, false)
                .child(swatch(c).absolute().left(px(6.0)).right(px(6.0)).bottom(px(2.0)).h(px(5.0)).rounded(px(2.0)))
        };
        let shown = self.home.color.map_or(Rgb(0, 0, 0), |p| p.rgb);
        let marker = self.home.highlight.and_then(|n| HIGHLIGHTS.iter().find(|h| h.0 == n)).map(|h| h.1);
        let font = column()
            .gap(px(6.0))
            .child(
                row()
                    .gap(px(4.0))
                    .child(div().w(px(wide)).child(self.home.font.clone()))
                    .child(div().w(px(62.0)).child(self.home.size.clone()))
                    .child(step("Increase Font Size", true))
                    .child(step("Decrease Font Size", false))
                    .child(self.case_button()),
            )
            .child(
                row()
                    .child(turn("text-b", "Bold", Toggle::Bold))
                    .child(turn("text-italic", "Italic", Toggle::Italic))
                    .child(split(Drop::Underline, turn("text-underline", "Underline", Toggle::Underline)))
                    .child(turn("text-strikethrough", "Strikethrough", Toggle::Strike))
                    .child(turn("text-subscript", "Subscript", Toggle::Sub))
                    .child(turn("text-superscript", "Superscript", Toggle::Super))
                    .child(split(
                        Drop::Highlight,
                        ink(
                            "highlighter",
                            t.amber,
                            "Text Highlight Color",
                            Act::Letters(CharChange::Highlight(self.home.highlight)),
                            marker,
                        ),
                    ))
                    .child(split(
                        Drop::Color,
                        ink(
                            "text-a-underline",
                            t.rose,
                            "Font Color",
                            Act::Letters(CharChange::Color(self.home.color)),
                            Some(shown),
                        ),
                    ))
                    .child(mark("eraser", t.text, "Clear All Formatting", Act::ClearAll, false)),
            );

        let list = look.list();
        let align = look.para(|p| p.align);
        let side = |image, name, a: Align| mark(image, t.text, name, Act::Align(a), align == Some(a));
        let from_right = look.para(|p| p.bidi);
        let way = |image, name, back| mark(image, t.text, name, Act::FromRight(back), from_right == Some(back));
        let deeper = |more| Act::Paras(vec![ParaChange::Deeper(more)]);
        let bulleted = matches!(list, Some(ListKind::Bullet { .. }));
        let numbered = matches!(list, Some(ListKind::Number { .. }));
        // Pressed on a list of any of its kinds, the button ends it.
        let kind = |of: bool, usual: &ListKind| Act::List(list.clone().filter(|_| of).unwrap_or(usual.clone()));
        let levels = matches!(list, Some(ListKind::Outline(_)));
        let paragraph = column()
            .gap(px(6.0))
            .child(
                row()
                    .child(split(
                        Drop::Bullets,
                        mark("list-bullets", t.green, "Bullets", kind(bulleted, &self.home.bullet), bulleted),
                    ))
                    .child(split(
                        Drop::Numbers,
                        mark("list-numbers", t.green, "Numbering", kind(numbered, &self.home.number), numbered),
                    ))
                    .child(split(
                        Drop::Levels,
                        mark("tree-structure", t.green, "Multilevel List", kind(levels, &ListKind::Outline(1)), levels),
                    ))
                    .child(mark("text-outdent", t.green, "Decrease Indent", deeper(false), false))
                    .child(mark("text-indent", t.green, "Increase Indent", deeper(true), false))
                    .child(mark("sort-ascending", t.green, "Sort…", Act::Sort, false))
                    .child(mark("paragraph", t.text, "Formatting Marks", Act::Signs, settings(cx).signs))
                    .child(way("paragraph-ltr", "Left-to-Right Text Direction", false)),
            )
            .child(
                row()
                    .child(side("text-align-left", "Align Left", Align::Left))
                    .child(side("text-align-center", "Center", Align::Center))
                    .child(side("text-align-right", "Align Right", Align::Right))
                    .child(side("text-align-justify", "Justify", Align::Justify))
                    .child(split(
                        Drop::Spacing,
                        mark("arrows-down-up", t.text, "Line Spacing", Act::Drop(Drop::Spacing), false),
                    ))
                    .child(split(
                        Drop::ParaShading,
                        ink(
                            "paint-bucket",
                            t.amber,
                            "Shading",
                            Act::Ground(self.home.ground),
                            self.home.ground.map(|p| p.rgb),
                        ),
                    ))
                    .child(split(Drop::ParaBorders, self.border_button(&s)))
                    .child(way("paragraph-rtl", "Right-to-Left Text Direction", true)),
            );
        let styles = self.gallery(&s, cards);
        let edit = |image, name, act| match matches!(fits, Fits::All | Fits::Editing) {
            true => low(image, t.violet, name, act, true),
            false => bare(image, t.violet, name, act, true).h(px(24.0)),
        };
        let editing = column()
            .gap(px(1.0))
            .child(edit("magnifying-glass", "Find", Act::Find))
            .child(edit("swap", "Replace", Act::Replace))
            .child(edit("selection-all", "Select All", Act::SelectAll));
        drop(look);
        drop(s);
        shelf()
            .child(group("Undo", undo))
            .child(group("Clipboard", clipboard))
            .child(group_with("Font", ("Font Settings", Act::Font), font))
            .child(group_with("Paragraph", ("Paragraph Settings", Act::Paragraph), paragraph))
            .child(match cards {
                0 => group("Styles", styles),
                // As wide as there is room for, whatever the names in it are.
                n => group("Styles", styles).w(px(n as f32 * (CARD + 6.0) + 38.0)).flex_grow(1.0),
            })
            .child(group("Editing", editing))
            .into_any_element()
    }

    /// Opens the list of ways to write letters.
    fn case_button(&self) -> Div {
        let (t, open) = (theme(), self.menu.as_ref().is_some_and(|m| m.of == Some(Drop::Case)));
        let button = press("Change Case", "Change Case", Act::Drop(Drop::Case), true)
            .aria_expanded(open)
            .h(px(30.0))
            .pl(px(6.0))
            .pr(px(4.0))
            .flex()
            .items_center()
            .gap(px(3.0))
            .rounded_full()
            .when(open, |d| d.bg(t.chosen))
            .hover(|s| s.bg(t.hover))
            .active(|s| s.bg(t.press))
            .child(icon("text-aa", 18.0, t.text))
            .child(icon("caret-down", 10.0, t.quiet));
        spotted(button, Drop::Case, &self.home.spots)
    }

    /// Draws the line that was chosen last, or takes it away.
    fn border_button(&self, s: &Session) -> gpui::Stateful<Div> {
        let (frames, pen) = (frames(s), &self.home.pen);
        // One paragraph has nothing inside of it.
        let edge = if frames(self.home.edge).has(self.home.edge) { self.home.edge } else { Edge::Bottom };
        let image = EDGES.iter().copied().flatten().find(|e| e.0 == edge).map_or("border-bottom", |e| e.1);
        let on = alike(frames(edge).line(edge), &pen.stroke());
        mark(image, theme().blue, "Borders", turn(edge, on, pen), on)
    }

    /// The styles that are offered first. Those next to the one there is now are in sight.
    fn gallery(&self, s: &Session, cards: usize) -> AnyElement {
        let t = theme();
        let open = self.menu.as_ref().is_some_and(|m| m.of == Some(Drop::Styles));
        if cards == 0 {
            let button =
                big("paint-brush", t.violet, "Styles", Act::Drop(Drop::Styles), true).when(open, |d| d.bg(t.chosen));
            return spotted(button, Drop::Styles, &self.home.spots).into_any_element();
        }
        let all = s.styles();
        let now = current_style(s, &all);
        let quick = all.iter().filter(|c| c.quick).count();
        let at = now.filter(|i| *i < quick).unwrap_or(0) / cards * cards;
        let shown = (at..(at + cards).min(quick)).map(|i| {
            let name = SharedString::from(all[i].draft.name.clone());
            let (act, more) = (Act::Style(name.clone()), Act::StyleMenu(name));
            let on = now == Some(i);
            press(("style", i), style_name(&all[i].draft.name), act, true)
                .aria_toggled(on.into())
                .flex_1()
                .min_w(px(CARD))
                .max_w(px(112.0))
                .overflow_hidden()
                .h(px(70.0))
                .rounded(px(14.0))
                .bg(if on { t.chosen } else { t.fill })
                .when(on, |d| d.border_color(t.chosen_edge))
                .hover(|s| s.bg(t.chosen))
                .active(|s| s.bg(t.press))
                .on_mouse_down(MouseButton::Right, move |_, w, cx| {
                    cx.stop_propagation();
                    w.dispatch_action(Box::new(Do(more.clone())), cx);
                })
                .child(card(s, &all[i]))
        });
        let more = unfolder(Drop::Styles, open).w(px(20.0)).h(px(70.0));
        spotted(
            div().w_full().min_w_0().flex().items_center().gap(px(6.0)).children(shown).child(more),
            Drop::Styles,
            &self.home.spots,
        )
        .flex_1()
        .min_w_0()
        .into_any_element()
    }

    /// Opens the list of a button, below it.
    pub(crate) fn unfold(&mut self, of: Drop, w: &mut Window, cx: &mut Context<Self>) {
        let Some((desk, _)) = &self.desk else { return };
        let at = self.home.spots.borrow().get(&of).map(|b| gpui::point(b.left(), b.bottom() + px(6.0)));
        let session = desk.read(cx).session().clone();
        let items = self.items(of, &session.borrow(), cx);
        self.menu = Some(Menu::new(at.unwrap_or_default(), Some(of), items, w, cx));
    }

    fn items(&self, of: Drop, s: &Session, cx: &mut Context<Self>) -> Vec<Item> {
        let t = theme();
        let look = s.look();
        let list = look.list();
        let lists = |kinds: Vec<(String, ListKind, Picture)>, columns, size| {
            let pick = |(name, kind, face): (String, ListKind, Picture)| Pick {
                more: None,
                on: list.as_ref() == Some(&kind),
                name: name.into(),
                act: Act::SetList(Some(kind)),
                face,
            };
            vec![
                Item::Grid(columns, size, 6.0, kinds.into_iter().map(pick).collect()),
                Item::Line,
                Item::act("x", t.quiet, "No List", Act::SetList(None), list.is_some()),
            ]
        };
        match of {
            Drop::Case => {
                let row = |(name, to): (&'static str, Case)| {
                    let face: Picture = Rc::new(move || div().child(name).into_any_element());
                    Item::Row(Pick { more: None, name: name.into(), act: Act::Case(to), on: false, face })
                };
                CASES.into_iter().map(row).collect()
            }
            Drop::ParaBorders => border_items(s, &self.home.pen),
            Drop::ParaShading => self.colors(of, "No Color", s.frame(s.framed()).shade, s, cx),
            Drop::Underline => {
                let now = look.letter(|f| (f.underline, f.underline_words)).filter(|u| u.0.is_some());
                let rows = UNDERLINES.iter().map(|(name, _, value)| {
                    let kind = kind_of(value);
                    Item::Row(Pick {
                        more: None,
                        name: (*name).into(),
                        act: Act::Letters(CharChange::Underline(Some(value))),
                        on: now == Some((Some(kind), *value == "words")),
                        face: Rc::new(move || underlined(name, kind)),
                    })
                });
                let none = Act::Letters(CharChange::Underline(None));
                rows.chain([Item::Line, Item::act("x", t.quiet, "No Underline", none, now.is_some())]).collect()
            }
            Drop::Highlight => {
                let now = look.letter(|f| f.highlight);
                let pick = |(name, c): &(&'static str, Rgb)| {
                    let c = *c;
                    Pick {
                        more: None,
                        name: apart(name),
                        act: Act::Letters(CharChange::Highlight(Some(name))),
                        on: now == Some(Some(c)),
                        face: Rc::new(move || swatch(Some(c)).size_full().into_any_element()),
                    }
                };
                let none = Act::Letters(CharChange::Highlight(None));
                vec![
                    Item::Title,
                    Item::Grid(5, (36.0, 28.0), 5.0, HIGHLIGHTS.iter().map(pick).collect()),
                    Item::Line,
                    Item::act("x", t.quiet, "No Color", none, now != Some(None)),
                ]
            }
            Drop::Color => self.colors(of, "Automatic", look.letter(|f| f.color), s, cx),
            Drop::Bullets => {
                let kind = |i: usize| {
                    let (font, sign) = BULLETS[i];
                    let face: Picture = Rc::new(move || {
                        list_face((0..3).map(|_| (0.0, bullet(font, sign).into_any_element())).collect())
                    });
                    (format!("Bullet {}", i + 1), ListKind::bullet(i), face)
                };
                lists((0..BULLETS.len()).map(kind).collect(), 4, (72.0, 66.0))
            }
            Drop::Numbers => {
                let kind = |i: usize| {
                    let (format, text) = NUMBERS[i];
                    let name = |n: i32| text.replace('%', &number(n, format));
                    let face: Picture = Rc::new(move || {
                        list_face((1..=3).map(|n| (0.0, div().child(name(n)).into_any_element())).collect())
                    });
                    (format!("Numbers {} {}", name(1), name(2)), ListKind::number(i), face)
                };
                lists((0..NUMBERS.len()).map(kind).collect(), 4, (72.0, 66.0))
            }
            Drop::Levels => {
                let kind = |i: usize| {
                    let name = move |l: usize| {
                        let put = |t: String, n: usize| t.replace(&format!("%{}", n + 1), &number(1, OUTLINES[i][n].0));
                        (0..=l).fold(OUTLINES[i][l].1.to_string(), put)
                    };
                    let face: Picture = Rc::new(move || {
                        let row = |l: usize| (l as f32 * 10.0, div().child(name(l)).into_any_element());
                        list_face((0..3).map(row).collect())
                    });
                    (format!("Levels {} {}", name(0), name(1)), ListKind::Outline(i), face)
                };
                let mut items = chapter_items(s);
                items.push(Item::Head("Lists in the Text"));
                items.extend(lists((0..OUTLINES.len()).map(kind).collect(), 3, (98.0, 66.0)));
                items.push(Item::act("sliders-horizontal", t.green, "Define Multilevel List…", Act::ListLevels, true));
                items
            }
            Drop::Appearance => appearance_items(cx),
            Drop::Contents => contents_items(s),
            Drop::ContentsLevel => level_items(s),
            Drop::NextNote => next_items(s),
            Drop::ConvertNotes => convert_items(s),
            Drop::Bibliography => bibliography_items(s),
            Drop::Zotero => zotero_items(s),
            Drop::Marks => mark_items(s, cx),
            Drop::Position | Drop::Wrap => picture_items(of, s),
            Drop::Table
            | Drop::SelectCells
            | Drop::DeleteCells
            | Drop::AutoFit
            | Drop::TableStyles
            | Drop::Shading
            | Drop::PenStyle
            | Drop::PenWidth
            | Drop::PenColor
            | Drop::Borders => self.table_items(of, s, cx),
            Drop::PageNumber | Drop::Margins | Drop::Orientation | Drop::Size | Drop::Columns | Drop::Breaks => {
                self.page_items(of, s, cx)
            }
            Drop::Spacing => {
                let now = look.para(|p| p.line);
                let rows = [1.0, 1.15, 1.5, 2.0, 2.5, 3.0].map(|n: f32| {
                    let same = |l: LineHeight| matches!(l, LineHeight::Multiple(m) if (m - n).abs() < 0.005);
                    let name = if n == 1.15 { "1.15".to_string() } else { format!("{n:.1}") };
                    Item::Row(Pick {
                        more: None,
                        name: name.clone().into(),
                        act: Act::Paras(vec![ParaChange::Line(LineHeight::Multiple(n))]),
                        on: now.is_some_and(same),
                        face: Rc::new(move || div().child(name.clone()).into_any_element()),
                    })
                });
                let space = |now: Option<f32>, add, remove, change: fn(f32) -> ParaChange| match now {
                    Some(n) if n > 0.0 => (remove, Act::Paras(vec![change(0.0)])),
                    _ => (add, Act::Paras(vec![change(12.0)])),
                };
                let (above, up) = space(
                    look.para(|p| p.before),
                    "Add Space Before Paragraph",
                    "Remove Space Before Paragraph",
                    ParaChange::Before,
                );
                let (below, down) = space(
                    look.para(|p| p.after),
                    "Add Space After Paragraph",
                    "Remove Space After Paragraph",
                    ParaChange::After,
                );
                rows.into_iter()
                    .chain([
                        Item::Line,
                        Item::act("arrow-line-up", t.green, above, up, true),
                        Item::act("arrow-line-down", t.green, below, down, true),
                        Item::Line,
                        Item::act("paragraph", t.green, "Line Spacing Options…", Act::Paragraph, true),
                    ])
                    .collect()
            }
            Drop::Styles => {
                let all = s.styles();
                let now = current_style(s, &all);
                let pick = |i: usize| {
                    let (choice, faces) = (all[i].clone(), typeface(s, &all[i].letters.ascii));
                    Pick {
                        name: style_name(&choice.draft.name),
                        act: Act::Style(choice.draft.name.clone().into()),
                        more: Some(Act::StyleMenu(choice.draft.name.clone().into())),
                        on: now == Some(i),
                        face: Rc::new(move || card_with(&choice, faces.clone())),
                    }
                };
                let grid =
                    |quick: bool| (0..all.len()).filter(|i| all[*i].quick == quick).map(pick).collect::<Vec<_>>();
                let size = (92.0, 70.0);
                let mut items = vec![Item::Grid(5, size, 6.0, grid(true))];
                let others = grid(false);
                if !others.is_empty() {
                    items.extend([Item::Head("Other Styles in This Document"), Item::Grid(5, size, 6.0, others)]);
                }
                items.extend([Item::Foot, Item::act("plus-circle", t.violet, "New Style…", Act::NewStyle, true)]);
                if let Some(i) = now {
                    items.extend(style_items(&all[i].draft.name));
                }
                items.push(Item::act("eraser", t.text, "Clear All Formatting", Act::ClearAll, true));
                items
            }
        }
    }

    /// What a colour is called.
    pub(crate) fn paint_name(paint: Paint, s: &Session) -> SharedString {
        let known = s.snapshot().theme.palette().into_iter().flatten().find(|(_, p)| *p == paint).map(|(name, _)| name);
        let usual = || STANDARD.iter().find(|c| c.1 == paint.rgb).map(|c| c.0.to_string());
        known.or_else(usual).unwrap_or_else(|| hex(paint.rgb)).into()
    }

    /// Colours to choose from. `none` is what there is without one, and `now` the colour of what is
    /// selected, unless there are several.
    pub(crate) fn colors(
        &self,
        of: Drop,
        none: &'static str,
        now: Option<Option<Rgb>>,
        s: &Session,
        cx: &mut Context<Self>,
    ) -> Vec<Item> {
        let pick = |(name, p): (String, Paint)| Pick {
            more: None,
            name: name.into(),
            act: painted(of, Some(p)),
            on: now == Some(Some(p.rgb)),
            face: Rc::new(move || swatch(Some(p.rgb)).size_full().into_any_element()),
        };
        let palette = s.snapshot().theme.palette();
        let theme = (0..6).flat_map(|row| palette.iter().map(move |c| c[row].clone()));
        self.home.hex.update(cx, |f, cx| f.set(&now.flatten().map_or(String::new(), hex), cx));
        let standard = STANDARD.into_iter().map(|(name, c)| pick((name.into(), Paint::plain(c))));
        vec![
            Item::Title,
            Item::Row(Pick {
                more: None,
                name: none.into(),
                act: painted(of, None),
                on: now == Some(None),
                face: Rc::new(move || div().child(none).into_any_element()),
            }),
            Item::Head("Theme Colors"),
            Item::Grid(10, (24.0, 22.0), 3.0, theme.map(pick).collect()),
            Item::Head("Standard Colors"),
            Item::Grid(10, (24.0, 22.0), 3.0, standard.collect()),
            Item::Line,
            Item::Field("Color code", self.home.hex.clone()),
        ]
    }

    /// What can be done with a style, at the mouse.
    pub(crate) fn style_menu(&mut self, name: &SharedString, w: &mut Window, cx: &mut Context<Self>) {
        let apply = Item::act(
            "paint-brush",
            theme().violet,
            format!("Apply {}", style_name(name)),
            Act::Style(name.clone()),
            true,
        );
        let items = std::iter::once(apply).chain(style_items(name)).collect();
        self.menu = Some(Menu::new(w.mouse_position(), None, items, w, cx));
    }

    /// Lets the boxes for the font and its size show what the selected text has.
    pub(crate) fn show_look(&self, w: &Window, cx: &mut App) {
        let Some((desk, _)) = &self.desk else { return };
        let look = desk.read(cx).session().borrow().look();
        let font = look.letter(|f| f.ascii.clone()).map_or("".into(), |f: Arc<str>| SharedString::from(f.to_string()));
        let size = look.letter(|f| f.size).map_or("".into(), |s| SharedString::from(size_name(s)));
        self.home.font.update(cx, |c, cx| c.set(font, w, cx));
        self.home.size.update(cx, |c, cx| c.set(size, w, cx));
    }

    /// Remembers what was chosen, for the buttons that give it again.
    pub(crate) fn remember(&mut self, act: &Act) {
        match act {
            Act::Letters(CharChange::Color(c)) => self.home.color = *c,
            Act::Letters(CharChange::Highlight(c)) => self.home.highlight = *c,
            Act::SetList(Some(k @ ListKind::Bullet { .. })) => self.home.bullet = k.clone(),
            Act::SetList(Some(k @ ListKind::Number { .. })) => self.home.number = k.clone(),
            Act::Ground(c) => self.home.ground = *c,
            // Without a line, all of them is what “No Border” takes away.
            Act::Lines(edge, line) if line.is_some() || *edge != Edge::All => self.home.edge = *edge,
            Act::PenStyle(style) => self.home.pen.style = *style,
            Act::PenWidth(width) => self.home.pen.width = *width,
            Act::PenColor(color) => self.home.pen.color = *color,
            _ => {}
        }
    }
}

/// Gives a colour to what a list of colours is for.
fn painted(of: Drop, paint: Option<Paint>) -> Act {
    match of {
        Drop::Shading => Act::Table(TableChange::Shade(paint)),
        Drop::PenColor => Act::PenColor(paint),
        Drop::ParaShading => Act::Ground(paint),
        _ => Act::Letters(CharChange::Color(paint)),
    }
}

pub(crate) fn hex(c: Rgb) -> String {
    format!("{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}

/// What can be done with a style itself.
fn style_items(name: &str) -> [Item; 2] {
    let (t, shown, name) = (theme(), style_name(name), SharedString::from(name.to_string()));
    let update = format!("Update {shown} to Match Selection");
    [
        Item::act("arrows-clockwise", t.violet, update, Act::MatchStyle(name.clone()), true),
        Item::act("pencil-simple", t.violet, format!("Modify {shown}…"), Act::ModifyStyle(name), true),
    ]
}

/// The style that is shown as the one in use: that of the letters, or else of the paragraphs.
fn current_style(s: &Session, all: &[StyleChoice]) -> Option<usize> {
    let look = s.look();
    let letters = look.letter(|f| f.style.clone()).flatten();
    let id = letters.or_else(|| look.para(|p| p.style.clone()))?;
    all.iter().position(|c| c.draft.id.as_ref() == Some(&id))
}

fn card(s: &Session, c: &StyleChoice) -> AnyElement {
    card_with(c, typeface(s, &c.letters.ascii))
}

/// A style as a card: what it looks like, and its name.
fn card_with(c: &StyleChoice, face: Option<SharedString>) -> AnyElement {
    let size = (c.letters.size * 1.25).clamp(12.0, 19.0);
    let raised = c.letters.baseline != Baseline::Normal;
    div()
        .size_full()
        .min_w_0()
        .px(px(9.0))
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .child(dressed(&c.letters, face, if raised { 11.0 } else { size }).child(sample(c))),
        )
        .child(
            div()
                .pb(px(7.0))
                .text_size(px(11.0))
                .line_height(px(14.0))
                .text_color(theme().quiet)
                .truncate()
                .child(style_name(&c.draft.name)),
        )
        .into_any_element()
}

/// Remembers where something is in the window, for a list to open below it.
pub(crate) fn spotted(d: impl IntoElement, of: Drop, spots: &Spots) -> Div {
    let spots = spots.clone();
    let seen = move |b, _: &mut Window, _: &mut App| {
        spots.borrow_mut().insert(of, b);
    };
    div().relative().child(d).child(canvas(seen, |_, _, _, _| ()).absolute().inset_0())
}

pub(crate) fn kind_of(value: &str) -> (LineStyle, bool) {
    match value {
        "double" => (LineStyle::Double, false),
        "thick" => (LineStyle::Single, true),
        "dotted" => (LineStyle::Dotted, false),
        "dash" => (LineStyle::Dashed, false),
        "dotDash" => (LineStyle::DotDash, false),
        "wave" => (LineStyle::Wave, false),
        _ => (LineStyle::Single, false),
    }
}

/// A line across the middle of a box.
pub(crate) fn drawn_line(style: LineStyle, thick: f32, ink: Hsla) -> gpui::Canvas<()> {
    canvas(
        |_, _, _| (),
        move |b: Bounds<Pixels>, (), w, _| {
            let y = b.center().y;
            stroke(gpui::point(b.left(), y), gpui::point(b.right(), y), px(thick), style, ink, w);
        },
    )
}

/// The name of a kind of line above the line itself.
fn underlined(name: &'static str, (style, thick): (LineStyle, bool)) -> AnyElement {
    let line = drawn_line(style, if thick { 2.5 } else { 1.0 }, theme().text);
    div()
        .flex_1()
        .flex()
        .items_center()
        .gap(px(16.0))
        .child(div().w(px(140.0)).child(name))
        .child(line.w(px(84.0)).h(px(8.0)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_as_they_are_shown() {
        assert_eq!(style_name("heading 1"), "Heading 1");
        assert_eq!(style_name("toc 2"), "TOC 2");
        assert_eq!(apart("darkBlue"), "Dark Blue");
        assert_eq!([11.0, 10.5].map(size_name), ["11", "10.5"]);
        assert_eq!(
            ["12", " 10,5 pt", "9.74", "0", "2000", "big"].map(read_size),
            [Some(12.0), Some(10.5), Some(9.5), None, None, None]
        );
        assert_eq!(hex(Rgb(1, 0xAB, 255)), "01ABFF");
    }
}
