//! The levels of a list: how the number of each one reads, where it stands, and the style it goes with.
//! All of them are in sight, and next to them is what can be said about the one that is chosen.
use crate::{
    amount::{Amount, Confirmed, Measure},
    combo::{Combo, Leaving},
    desk::Desk,
    dialog::{Deed, Form},
    field::{Field, Typed},
    home::{dressed, style_name, typeface},
    kit::{card, framed, line, radio, segments, switch_line, tipped},
    size::px,
    theme::theme,
};
use gpui::{
    AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    MouseButton, Render, Role, ScrollHandle, SharedString, Subscription, Window, div, prelude::*,
};
use write_doc::{
    format::{CharFormat, StyleKind},
    levels::LevelDraft,
    model::Props,
    numbering::{Suffix, number},
};
use write_session::ListLevels;

/// Ways to write a number, as files name them.
const LOOKS: [&str; 9] = [
    "decimal",
    "decimalZero",
    "upperRoman",
    "lowerRoman",
    "upperLetter",
    "lowerLetter",
    "ordinal",
    "cardinalText",
    "ordinalText",
];
const NO_NUMBER: &str = "No number";
const BULLET: &str = "Bullet";
const NO_STYLE: &str = "No style";
const NEVER: &str = "Never";
const FOLLOWS: [(&str, Suffix); 3] = [("Tab", Suffix::Tab), ("Space", Suffix::Space), ("Nothing", Suffix::Nothing)];
const SIDES: [(&str, &str); 3] = [("Left", "left"), ("Center", "center"), ("Right", "right")];
const LEVELS: [&str; 9] =
    ["Level 1", "Level 2", "Level 3", "Level 4", "Level 5", "Level 6", "Level 7", "Level 8", "Level 9"];
/// Where numbers and text can stand, in points.
const PLACES: (f32, f32) = (-72.0, 720.0);

/// Stands in the box for the number of a level, as files write it with a percent sign.
fn sign(level: usize) -> char {
    char::from_u32('①' as u32 + level as u32).unwrap_or('?')
}

fn shown_text(text: &str) -> String {
    (0..9).fold(text.to_string(), |t, l| t.replace(&format!("%{}", l + 1), &sign(l).to_string()))
}

fn kept_text(text: &str) -> String {
    (0..9).fold(text.to_string(), |t, l| t.replace(sign(l), &format!("%{}", l + 1)))
}

fn look_name(format: &str) -> SharedString {
    match format {
        "none" => NO_NUMBER.into(),
        "bullet" => BULLET.into(),
        _ => format!("{}, …", [1, 2, 3].map(|n| number(n, format)).join(", ")).into(),
    }
}

/// A style that levels can go with.
struct Known {
    name: String,
    letters: CharFormat,
    face: Option<SharedString>,
}

pub struct LevelForm {
    desk: Entity<Desk>,
    was: ListLevels,
    now: ListLevels,
    /// The chosen level as it was when it was chosen.
    base: LevelDraft,
    /// What stands in front of each level.
    numbers: [String; 9],
    styles: Vec<Known>,
    list: FocusHandle,
    seen: ScrollHandle,
    style: Entity<Combo>,
    look: Entity<Combo>,
    text: Entity<Field>,
    start: Entity<Amount>,
    again: Entity<Combo>,
    follow: Entity<Combo>,
    places: [Entity<Amount>; 2],
    measure: Measure,
    _watch: Vec<Subscription>,
}

impl EventEmitter<Confirmed> for LevelForm {}

impl Focusable for LevelForm {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.list.clone()
    }
}

impl LevelForm {
    pub fn new(
        desk: Entity<Desk>,
        levels: ListLevels,
        measure: Measure,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let styles = {
            let s = desk.read(cx).session().borrow();
            let all = s.styles();
            let known = |name: &str, letters: &CharFormat| Known {
                name: name.into(),
                letters: letters.clone(),
                face: typeface(&s, &letters.ascii),
            };
            let paras = all.iter().filter(|c| c.draft.kind == StyleKind::Paragraph);
            let mut of: Vec<Known> = paras.map(|c| known(&c.draft.name, &c.letters)).collect();
            // A list can also go with styles that are not offered elsewhere.
            let formats = &s.layout().formats;
            for name in levels.levels.iter().filter_map(|l| l.style.as_ref()) {
                let hidden = formats.named(name).filter(|_| !of.iter().any(|k| k.name == *name));
                of.extend(hidden.map(|h| known(name, &formats.run(&h.id, None, &Props::default()))));
            }
            // The headings are what most lists of this kind are for.
            of.sort_by_key(|k| (!k.name.starts_with("heading "), k.name.to_lowercase()));
            of
        };
        let names = [NO_STYLE.into()].into_iter().chain(styles.iter().map(|k| style_name(&k.name))).collect();
        let follows = FOLLOWS.map(|f| f.0.into()).to_vec();
        let mut choice =
            |name, options: Vec<SharedString>| cx.new(|cx| Combo::new(name, options, false, Leaving::Keeps, w, cx));
        let style = choice("Style", names);
        let look = choice("Number style", vec![]);
        let again = choice("Begin again", vec![]);
        let follow = choice("Followed by", follows);
        let text = cx.new(|cx| {
            let mut f = Field::new("Number text", "", w, cx);
            f.signs = Some(|c| (sign(0)..=sign(8)).contains(&c));
            f
        });
        let start = cx.new(|cx| Amount::new("Start at", Measure::Count, (0.0, 32767.0), None, w, cx));
        let places = ["Number position", "Text position"]
            .map(|name| cx.new(|cx| Amount::new(name, measure, PLACES, None, w, cx)));
        let mut watch = Vec::new();
        for c in [&style, &look, &again, &follow] {
            watch.push(cx.observe(c, |f, _, cx| f.take(cx)));
            watch.push(cx.subscribe(c, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        for a in places.iter().chain([&start]) {
            watch.push(cx.observe(a, |f, _, cx| f.take(cx)));
            watch.push(cx.subscribe(a, |_, _, _: &Confirmed, cx| cx.emit(Confirmed)));
        }
        watch.push(cx.subscribe(&text, |f, _, e: &Typed, cx| match e {
            Typed::Enter(_) => cx.emit(Confirmed),
            Typed::Changed(_) => f.take(cx),
            _ => {}
        }));
        let base = levels.levels[levels.at].clone();
        let mut form = LevelForm {
            desk,
            was: levels.clone(),
            now: levels,
            base,
            numbers: Default::default(),
            styles,
            list: cx.focus_handle().tab_stop(true),
            seen: ScrollHandle::new(),
            style,
            look,
            text,
            start,
            again,
            follow,
            places,
            measure,
            _watch: watch,
        };
        form.count(cx);
        form.turn_to(form.now.at, cx);
        form
    }

    /// Works out what stands in front of each level.
    fn count(&mut self, cx: &mut Context<Self>) {
        self.numbers = self.desk.read(cx).session().borrow().level_numbers(&self.now).unwrap_or_default();
        cx.notify();
    }

    /// Shows what is said about another level.
    fn turn_to(&mut self, l: usize, cx: &mut Context<Self>) {
        self.now.at = l;
        self.seen.scroll_to_item(l);
        self.base = self.now.levels[l].clone();
        let d = self.base.clone();
        let style = d.style.as_ref().map_or(NO_STYLE.into(), |s| style_name(s));
        let mut looks: Vec<SharedString> = LOOKS.iter().map(|f| look_name(f)).collect();
        // One that this list does not have stays as it is.
        if !LOOKS.contains(&&*d.format) && !matches!(&*d.format, "none" | "bullet") {
            looks.push(look_name(&d.format));
        }
        looks.extend([BULLET.into(), NO_NUMBER.into()]);
        let after = |l: usize| SharedString::from(format!("After level {l}"));
        let agains: Vec<SharedString> = (1..=l).rev().map(after).chain([NEVER.into()]).collect();
        let again = if d.restart == 0 { NEVER.into() } else { after(d.restart) };
        let follow = FOLLOWS.iter().find(|f| f.1 == d.follow).map_or("Tab", |f| f.0);
        self.style.update(cx, |c, cx| c.put(style, cx));
        self.look.update(cx, |c, cx| {
            c.offer(looks.into(), None);
            c.put(look_name(&d.format), cx);
        });
        self.again.update(cx, |c, cx| {
            c.offer(agains.into(), None);
            c.put(again, cx);
        });
        self.follow.update(cx, |c, cx| c.put(follow.into(), cx));
        self.text.update(cx, |f, cx| f.set(&shown_text(&d.text), cx));
        self.start.update(cx, |a, cx| a.set(Measure::Count, Some(d.start as f32), cx));
        for (a, v) in self.places.iter().zip([d.at, d.text_at]) {
            a.update(cx, |a, cx| a.set(self.measure, Some(v), cx));
        }
        cx.notify();
    }

    /// The format that is chosen, as files name it.
    fn format(&self, cx: &App) -> String {
        let name = self.look.read(cx).value(cx);
        // Some that are not the same look so for small numbers.
        let all = [&*self.base.format].into_iter().chain(LOOKS).chain(["none", "bullet"]);
        let found = all.into_iter().find(|f| look_name(f) == name);
        found.unwrap_or(&self.base.format).to_string()
    }

    /// Takes over what the boxes have.
    fn take(&mut self, cx: &mut Context<Self>) {
        let l = self.now.at;
        let old = self.now.levels[l].clone();
        let style = self.style.read(cx).value(cx);
        let known = self.base.style.iter().chain(self.styles.iter().map(|k| &k.name));
        let style = known.into_iter().find(|k| style_name(k) == style).cloned();
        let again = self.again.read(cx).value(cx);
        let restart = again.strip_prefix("After level ").and_then(|n| n.parse().ok()).unwrap_or(0);
        let follow = self.follow.read(cx).value(cx);
        let follow = FOLLOWS.iter().find(|f| *f.0 == *follow).map_or(self.base.follow, |f| f.1);
        let given = |a: &Entity<Amount>, usual: f32| a.read(cx).changed(cx).ok().flatten().unwrap_or(usual);
        let start = given(&self.start, self.base.start as f32) as i32;
        let [at, text_at] = [(0, self.base.at), (1, self.base.text_at)].map(|(i, v)| given(&self.places[i], v));
        let format = self.format(cx);
        // A sign that was in the text itself is no number, unless the text is another one now.
        let mut text = match self.text.read(cx).text() {
            t if t == shown_text(&self.base.text) => self.base.text.clone(),
            t => kept_text(t),
        };
        // The sign of a bullet and a number stand for different things.
        let sign = match (&*old.format, &*format) {
            (a, b) if a == b => None,
            (_, "bullet") => Some("•".to_string()),
            ("bullet", _) => Some(format!("%{}.", l + 1)),
            _ => None,
        };
        if let Some(sign) = sign {
            self.text.update(cx, |f, cx| f.set(&shown_text(&sign), cx));
            text = sign;
        }
        let new = LevelDraft {
            style,
            format,
            text,
            start,
            restart: if l == 0 { self.base.restart } else { restart },
            follow,
            at,
            text_at,
            ..old.clone()
        };
        if new != old {
            self.put(new, cx);
        }
    }

    fn put(&mut self, new: LevelDraft, cx: &mut Context<Self>) {
        // A style has one level only.
        let taken = |l: &&mut LevelDraft| new.style.is_some() && l.style == new.style;
        self.now.levels.iter_mut().filter(taken).for_each(|l| l.style = None);
        self.now.levels[self.now.at] = new;
        self.count(cx);
    }

    fn on_key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let at = self.now.at;
        let to = match e.keystroke.key.as_str() {
            _ if e.keystroke.modifiers.modified() => return,
            "up" => at.saturating_sub(1),
            "down" => (at + 1).min(8),
            "home" => 0,
            "end" => 8,
            _ => return,
        };
        cx.stop_propagation();
        self.turn_to(to, cx);
    }

    // --- Drawing --------------------------------------------------------------------------------

    /// All levels one below the other, as they would stand on a page.
    fn levels(&self, w: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let focused = self.list.is_focused(w);
        // Where the text of a level begins, with all of them in the sheet.
        let far = self.now.levels.iter().map(|l| l.text_at.max(l.at)).fold(0.0, f32::max);
        let scale = (150.0 / far.max(1.0)).min(1.0);
        // In a list that has nothing to do with styles, there is no need to speak of them.
        let other = if self.now.levels.iter().any(|l| l.style.is_some()) { NO_STYLE } else { "Text" };
        let rows = LEVELS.iter().enumerate().map(|(l, name)| {
            let (d, number) = (&self.now.levels[l], &self.numbers[l]);
            let known = d.style.as_ref().and_then(|s| self.styles.iter().find(|k| k.name == *s));
            let style = d.style.as_ref().map_or(other.into(), |s| style_name(s));
            let on = l == self.now.at;
            let words = |text: SharedString| {
                match known {
                    Some(k) => {
                        let size = (k.letters.size * 1.1).clamp(12.0, 17.0);
                        dressed(&k.letters, k.face.clone(), size)
                    }
                    None => div().text_size(px(13.0)).text_color(if other == NO_STYLE { t.quiet } else { t.text }),
                }
                .flex_none()
                .child(text)
            };
            let (at, text_at) = (d.at.max(0.0) * scale, d.text_at.max(0.0) * scale);
            // A tab goes to where the text stands, and a space needs no more than itself.
            let gap = match d.follow {
                Suffix::Tab => 10.0,
                Suffix::Space => 5.0,
                Suffix::Nothing => 0.0,
            };
            let front = div()
                .flex_none()
                .when(d.follow == Suffix::Tab, |d| d.min_w(px((text_at - at).max(0.0))))
                .pr(px(if number.is_empty() { 0.0 } else { gap }))
                .child(words(number.clone().into()));
            div()
                .id(("level", l))
                .role(Role::ListBoxOption)
                .aria_label(format!("{name}, {}", [number, &*style].join(" ").trim()))
                .aria_selected(on)
                .when(on, |d| d.aria_active_descendant())
                .debug_selector(|| name.to_string())
                .flex_1()
                .min_h(px(38.0))
                .pl(px(8.0))
                .pr(px(10.0))
                .rounded(px(11.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .overflow_hidden()
                .when(on, |d| d.bg(t.chosen))
                .when(!on, |d| d.hover(|s| s.bg(t.hover)))
                .on_click(cx.listener(move |f, _, w, cx| {
                    w.focus(&f.list, cx);
                    f.turn_to(l, cx);
                }))
                .child(
                    div()
                        .w(px(14.0))
                        .flex_none()
                        .text_size(px(11.0))
                        .text_color(if on { t.accent } else { t.quiet })
                        .child((l + 1).to_string()),
                )
                .child(div().flex().items_center().pl(px(at)).child(front).child(words(style)))
        });
        div()
            .id("levels")
            .role(Role::ListBox)
            .aria_label("Levels")
            .track_focus(&self.list)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.seen)
            .p(px(8.0))
            .rounded(px(16.0))
            .border_1()
            .border_color(if focused { t.accent } else { gpui::transparent_black() })
            .bg(t.surface)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .children(rows)
            .into_any_element()
    }

    /// Buttons that put the number of a level into the text.
    fn signs(&self, cx: &mut Context<Self>) -> AnyElement {
        let signs = (0..=self.now.at).map(|l| {
            let name = SharedString::from(format!("Insert the number of level {}", l + 1));
            let selector = name.clone();
            tipped(div().id(("sign", l)), name.clone())
                .role(Role::Button)
                .aria_label(name)
                .debug_selector(|| selector.to_string())
                .tab_index(0)
                .border_1()
                .border_color(gpui::transparent_black())
                .focus_visible(|s| s.border_color(theme().chosen_edge))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .size(px(26.0))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(16.0))
                .text_color(theme().accent)
                .hover(|s| s.bg(theme().hover))
                .on_click(cx.listener(move |f, _, _, cx| {
                    f.text.update(cx, |f, cx| f.insert(&sign(l).to_string(), cx));
                }))
                .child(sign(l).to_string())
        });
        line("Insert level", div().flex().children(signs)).into_any_element()
    }
}

impl Render for LevelForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = self.now.at;
        let d = self.now.levels[l].clone();
        let held = |wide: f32, what: AnyElement| div().w(px(wide)).flex_none().child(what);
        let row = |name: &'static str, wide, what: AnyElement| line(name, held(wide, what)).into_any_element();
        let numbered = !matches!(&*d.format, "none" | "bullet");
        let mut number = vec![
            row("Number style", 210.0, self.look.clone().into_any_element()),
            row(
                "Number text",
                210.0,
                framed(self.text.focus_handle(cx).is_focused(w)).child(self.text.clone()).into_any_element(),
            ),
        ];
        if numbered {
            number.push(self.signs(cx));
            number.push(row("Start at", 98.0, self.start.clone().into_any_element()));
        }
        if l > 0 && numbered {
            number.push(row("Begin again", 160.0, self.again.clone().into_any_element()));
        }
        if l > 0 && d.format != "bullet" {
            let digits = switch_line("Only digits", "Writes 1.1 where it would be I.1", Some(d.legal));
            number.push(
                digits
                    .on_click(cx.listener(|f, _, _, cx| {
                        let mut new = f.now.levels[f.now.at].clone();
                        new.legal = !new.legal;
                        f.put(new, cx);
                    }))
                    .into_any_element(),
            );
        }
        let sides = SIDES.map(|(name, value)| {
            radio(name, d.align == value)
                .h(px(26.0))
                .px(px(14.0))
                .on_click(cx.listener(move |f, _, _, cx| {
                    let new = LevelDraft { align: value.into(), ..f.now.levels[f.now.at].clone() };
                    f.put(new, cx);
                }))
                .child(name)
        });
        let on = SIDES.iter().position(|s| s.1 == d.align);
        let sides = segments("level-sides", on, sides.into(), w, cx).role(Role::RadioGroup).aria_label("Alignment");
        let [at, text_at] = self.places.clone();
        let place = vec![
            row("Number position", 98.0, at.into_any_element()),
            line("Alignment", sides).into_any_element(),
            row("Text position", 98.0, text_at.into_any_element()),
            row("Followed by", 120.0, self.follow.clone().into_any_element()),
        ];
        let style = vec![row("Style", 210.0, self.style.clone().into_any_element())];
        let column = || div().flex().flex_col().gap(px(14.0));
        div().h_full().flex().gap(px(16.0)).child(div().flex_1().min_w_0().h_full().child(self.levels(w, cx))).child(
            column()
                .id("level-boxes")
                .w(px(360.0))
                .flex_none()
                .h_full()
                .overflow_y_scroll()
                .child(card(Some(LEVELS[l]), style))
                .child(card(None, number))
                .child(card(None, place)),
        )
    }
}

impl Form for Entity<LevelForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (780.0, Some(554.0))
    }
    fn scrolls(&self) -> bool {
        true
    }
    fn deed(&self, cx: &App) -> Result<Option<Deed>, SharedString> {
        let f = self.read(cx);
        for a in f.places.iter().chain([&f.start]) {
            a.read(cx).given(cx)?;
        }
        let new = f.now.clone();
        let same = new.list.is_some() && new.levels == f.was.levels;
        Ok((!same).then(|| Deed::change(move |s| s.set_levels(&new))))
    }
}
