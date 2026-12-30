//! Letters that show on the tabs and the controls of the ribbon when Alt is pressed, and that press
//! them. They are those of Word wherever it has the same command.
use crate::{
    act::Act,
    kit::strong,
    size::px,
    theme::{floating, theme},
    window::{Shell, Tab},
};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Context, FocusHandle, Global, IntoElement, KeyDownEvent, Pixels,
    ScrollHandle, SharedString, Window, WindowId, canvas, div, point, prelude::*,
};
use std::collections::HashMap;

/// What a control does when it is pressed.
#[derive(Clone)]
pub enum Does {
    Act(Act),
    Show(Tab),
    /// It is a box to write in.
    Focus(FocusHandle),
    /// Nothing that letters could do: there is no use for it now, or it is a smaller part of a control
    /// that has letters.
    Nothing,
}

#[derive(Clone)]
pub struct Control {
    pub name: SharedString,
    pub does: Does,
    pub place: Bounds<Pixels>,
}

/// The controls of the title bar, of the ribbon and of an open menu, as they were drawn last. Those of
/// a menu have no letters: they are listed so that a test can tell whether it tried them all.
#[derive(Default)]
pub struct Controls {
    /// The part of the window that is being laid out, if it is one of these.
    part: Option<Part>,
    pub top: Vec<Control>,
    pub ribbon: Vec<Control>,
    pub menu: Vec<Control>,
}

/// Every window has its own.
#[derive(Default)]
struct Windows(HashMap<WindowId, Controls>);

impl Global for Windows {}

#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Top,
    Ribbon,
    Menu,
}

impl Controls {
    pub fn of<'a>(w: &Window, cx: &'a App) -> Option<&'a Controls> {
        cx.try_global::<Windows>()?.0.get(&w.window_handle().window_id())
    }

    fn change<'a>(w: &Window, cx: &'a mut App) -> &'a mut Controls {
        cx.default_global::<Windows>().0.entry(w.window_handle().window_id()).or_default()
    }

    /// The window is gone.
    pub(crate) fn forget(window: WindowId, cx: &mut App) {
        cx.default_global::<Windows>().0.remove(&window);
    }

    fn list(&mut self, p: Part) -> &mut Vec<Control> {
        match p {
            Part::Top => &mut self.top,
            Part::Ribbon => &mut self.ribbon,
            Part::Menu => &mut self.menu,
        }
    }
}

/// Stands before the controls of a part of the window, and after them with `None`.
pub fn part(p: Option<Part>) -> impl IntoElement {
    let begin = move |_, w: &mut Window, cx: &mut App| {
        let c = Controls::change(w, cx);
        c.part = p;
        if let Some(p) = p {
            c.list(p).clear();
        }
    };
    canvas(begin, |_, _, _, _| ()).absolute().size_0()
}

/// Lies over a control and lists it, if it is in one of the parts.
pub fn listing(name: impl Into<SharedString>, does: Does) -> impl IntoElement {
    let name = name.into();
    let list = move |place, w: &mut Window, cx: &mut App| {
        let c = Controls::change(w, cx);
        if let Some(p) = c.part {
            c.list(p).push(Control { name, does, place });
        }
    };
    canvas(list, |_, _, _, _| ()).absolute().inset_0()
}

const TOP: &[(&str, &str)] = &[
    ("File tab", "F"),
    ("Home tab", "H"),
    ("Insert tab", "N"),
    ("Layout tab", "P"),
    ("References tab", "S"),
    ("Review tab", "R"),
    ("View tab", "W"),
    ("Header & Footer tab", "JH"),
    ("Table Design tab", "JT"),
    ("Table Layout tab", "JL"),
    ("Picture Format tab", "JP"),
    ("Save", "1"),
];

/// The keys that open a tab, in words.
pub(crate) fn tab_key(name: &str) -> SharedString {
    let code = TOP.iter().find(|(tab, _)| tab.strip_suffix(" tab") == Some(name)).map_or("", |t| t.1);
    code.chars().fold("Alt".to_string(), |all, c| all + "+" + &c.to_string()).into()
}

/// The letters on a tab. A list that belongs to a button has them, and not the button.
pub fn letters(tab: Tab) -> &'static [(&'static str, &'static str)] {
    match tab {
        Tab::File => &[("New", "N"), ("Open", "O"), ("Save", "S"), ("Save As", "A"), ("Export PDF", "E")],
        Tab::Home => &[
            ("Undo", "AZ"),
            ("Redo", "AY"),
            ("Paste", "V"),
            ("Cut", "X"),
            ("Copy", "C"),
            ("Format Painter", "FP"),
            ("Font", "FF"),
            ("Font Size", "FS"),
            ("Increase Font Size", "FG"),
            ("Decrease Font Size", "FK"),
            ("Change Case", "7"),
            ("Clear All Formatting", "E"),
            ("Font Settings", "FN"),
            ("Bold", "1"),
            ("Italic", "2"),
            ("Underline", "3"),
            ("Kinds of Underline", "FU"),
            ("Strikethrough", "4"),
            ("Subscript", "5"),
            ("Superscript", "6"),
            ("Highlight Colors", "I"),
            ("Font Colors", "FC"),
            ("Kinds of Bullets", "U"),
            ("Kinds of Numbers", "N"),
            ("Kinds of Multilevel Lists", "M"),
            ("Decrease Indent", "AO"),
            ("Increase Indent", "AI"),
            ("Left-to-Right Text Direction", "TL"),
            ("Right-to-Left Text Direction", "TR"),
            ("Align Left", "AL"),
            ("Center", "AC"),
            ("Align Right", "AR"),
            ("Justify", "AJ"),
            ("Line and Paragraph Spacing", "K"),
            ("Sort…", "SO"),
            ("Formatting Marks", "8"),
            ("Shading Colors", "H"),
            ("Kinds of Borders", "B"),
            ("Paragraph Settings", "PG"),
            ("Styles", "L"),
            ("All Styles", "L"),
            ("Find", "FD"),
            ("Replace", "R"),
            ("Select All", "SL"),
        ],
        Tab::Insert => &[
            ("Blank Page", "NP"),
            ("Page Break", "B"),
            ("Table", "T"),
            ("Picture…", "P"),
            ("Header", "H"),
            ("Footer", "O"),
            ("Page Number", "NU"),
            ("Link…", "I"),
            ("Bookmark…", "K"),
            ("Cross-reference…", "RF"),
            ("Qur’an Verse…", "Q"),
            ("Transliteration", "L"),
        ],
        Tab::References => &[
            ("Table of Contents", "T"),
            ("Add Text", "A"),
            ("Update Table", "U"),
            ("Insert Footnote", "F"),
            ("Insert Endnote", "E"),
            ("Own Mark…", "K"),
            ("Next Footnote", "O"),
            ("Show Note", "H"),
            ("Back to Text", "B"),
            ("Convert Notes", "V"),
            ("Note Options…", "Q"),
            ("Insert Caption…", "P"),
            ("Table of Figures…", "G"),
            ("Cross-reference…", "RF"),
        ],
        Tab::Layout => &[
            ("Margins", "M"),
            ("Orientation", "O"),
            ("Size", "SZ"),
            ("Columns", "J"),
            ("Breaks", "B"),
            ("Page Borders…", "PB"),
            ("Page Setup…", "SP"),
            ("Indent Left", "IL"),
            ("Indent Right", "IR"),
            ("Spacing Before", "SB"),
            ("Spacing After", "SA"),
            ("Paragraph…", "PG"),
        ],
        Tab::Review => &[("Check Spelling", "S"), ("Mark Mistakes", "M"), ("Dictionary…", "D"), ("Language…", "U")],
        Tab::View => &[
            ("Navigation Pane", "K"),
            ("Ruler", "R"),
            ("Structure", "T"),
            ("Zoom Out", "ZO"),
            ("Zoom In", "ZI"),
            ("100%", "J"),
            ("One Page", "1"),
            ("Multiple Pages", "2"),
            ("Page Width", "I"),
            ("Appearance", "A"),
            ("Dark Page", "D"),
        ],
        Tab::Margin => &[
            ("Page Number", "NU"),
            ("Go to Header", "GH"),
            ("Go to Footer", "GF"),
            ("Previous", "R"),
            ("Next", "X"),
            ("Different First Page", "A"),
            ("Different Odd & Even Pages", "V"),
            ("Link to Previous", "K"),
            ("Header from Top", "T"),
            ("Footer from Bottom", "B"),
            ("Close Header and Footer", "C"),
        ],
        Tab::TableDesign => &[
            ("Header Row", "A"),
            ("Total Row", "T"),
            ("Banded Rows", "R"),
            ("First Column", "M"),
            ("Last Column", "N"),
            ("Banded Columns", "U"),
            ("All Table Styles", "S"),
            ("Shading", "H"),
            ("Line Style", "L"),
            ("Line Width", "W"),
            ("Line Color", "C"),
            ("Borders", "B"),
        ],
        Tab::TableLayout => &[
            ("Select", "K"),
            ("Repeat Header Rows", "J"),
            ("Sort…", "SO"),
            ("Align Table Left", "GL"),
            ("Center Table", "GC"),
            ("Align Table Right", "GR"),
            ("Delete", "D"),
            ("Insert Above", "A"),
            ("Insert Below", "BE"),
            ("Insert Left", "L"),
            ("Insert Right", "R"),
            ("Merge Cells", "M"),
            ("Split Cells…", "P"),
            ("Split Table", "Q"),
            ("AutoFit", "F"),
            ("Row Height", "H"),
            ("Column Width", "W"),
            ("Distribute Rows", "O"),
            ("Distribute Columns", "U"),
            ("Align Top Left", "TL"),
            ("Align Top Center", "TC"),
            ("Align Top Right", "TR"),
            ("Align Center Left", "CL"),
            ("Align Center", "CC"),
            ("Align Center Right", "CR"),
            ("Align Bottom Left", "BL"),
            ("Align Bottom Center", "BC"),
            ("Align Bottom Right", "BR"),
        ],
        Tab::Picture => &[
            ("Change Picture…", "G"),
            ("Reset Size", "Q"),
            ("Alt Text…", "AT"),
            ("Position", "PO"),
            ("Wrap Text", "TW"),
            ("Bring Forward", "AF"),
            ("Send Backward", "AE"),
            ("Bring to Front", "BF"),
            ("Send to Back", "BK"),
            ("Height", "H"),
            ("Width", "W"),
        ],
    }
}

/// Which letters show now.
#[derive(Clone, PartialEq)]
pub(crate) struct KeyTips {
    /// The tab whose controls have them, or none while the tabs themselves do.
    tab: Option<Tab>,
    /// What was typed of them so far, in capitals.
    typed: String,
}

impl KeyTips {
    pub fn on_tabs() -> KeyTips {
        KeyTips { tab: None, typed: String::new() }
    }

    pub fn on(tab: Tab) -> KeyTips {
        KeyTips { tab: Some(tab), typed: String::new() }
    }

    pub fn deep(&self) -> bool {
        self.tab.is_some()
    }

    /// The controls that can still be meant, with their letters.
    fn left(&self, w: &Window, cx: &App) -> Vec<(String, Control)> {
        let Some(c) = Controls::of(w, cx) else { return vec![] };
        let (list, codes) = match self.tab {
            None => (&c.top, TOP),
            Some(tab) => (&c.ribbon, letters(tab)),
        };
        let mut files = 0;
        let code = |c: &Control| match &c.does {
            Does::Nothing => None,
            Does::Act(Act::OpenFile(_)) => {
                files += 1;
                Some(files.to_string())
            }
            _ => codes.iter().find(|(name, _)| *name == c.name.as_ref()).map(|(_, code)| code.to_string()),
        };
        let all = list.iter().map(code).zip(list).filter_map(|(code, c)| Some((code?, c.clone())));
        all.filter(|(code, _)| code.starts_with(&self.typed)).collect()
    }

    /// The letters, each at the lower edge of its control, unless that is where the tabs or the ribbon are
    /// scrolled away.
    pub fn show(&self, tabs: ScrollHandle, ribbon: ScrollHandle) -> impl IntoElement {
        let me = self.clone();
        let place = move |_, w: &mut Window, cx: &mut App| {
            let shows = |c: &Control| match c.does {
                Does::Show(_) => in_sight(c, &tabs),
                _ => !me.deep() || in_sight(c, &ribbon),
            };
            let there = me.left(w, cx).into_iter().filter(|(_, c)| shows(c));
            there.map(|(code, c)| badge(code, me.typed.len(), &c, w, cx)).collect::<Vec<_>>()
        };
        canvas(place, |_, mut badges, w, cx| badges.iter_mut().for_each(|b| b.paint(w, cx))).absolute().size_0()
    }
}

/// Whether all of a control is in the part of a strip that shows.
fn in_sight(c: &Control, strip: &ScrollHandle) -> bool {
    let view = strip.bounds();
    c.place.left() >= view.left() && c.place.right() <= view.right()
}

fn badge(code: String, typed: usize, c: &Control, w: &mut Window, cx: &mut App) -> AnyElement {
    let t = theme();
    let (done, left) = code.split_at(typed);
    let name = format!("Key {code}");
    let mut badge = strong(div())
        .debug_selector(|| name)
        .h(px(18.0))
        .min_w(px(18.0))
        .px(px(5.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(t.chip)
        .shadow(floating())
        .text_size(px(11.0))
        .line_height(px(14.0))
        .text_color(t.on_chip)
        .child(div().opacity(0.6).child(done.to_string()))
        .child(left.to_string())
        .into_any_element();
    let size = badge.layout_as_root(AvailableSpace::min_size(), w, cx);
    // Buttons in rows, with an image before their words, stand too close for letters below them. There
    // the letters take the place of the image.
    let row =
        matches!(&c.does, Does::Act(a) if !matches!(a, Act::Drop(_))) && c.place.size.width > c.place.size.height * 2.0;
    let at = if row {
        point(c.place.left() + px(16.0) - size.width / 2.0, c.place.center().y - size.height / 2.0)
    } else {
        point(c.place.center().x - size.width / 2.0, c.place.bottom() - px(8.0))
    };
    badge.prepaint_at(at, w, cx);
    badge
}

impl Shell {
    /// Takes a letter that stands for a control. With Alt held down, that begins with the tabs.
    pub(crate) fn on_letter(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let (key, m) = (&e.keystroke.key, e.keystroke.modifiers);
        if m.control || m.platform || m.function || key.chars().count() != 1 {
            // It has something else to do.
            if self.tips.take().is_some() {
                cx.notify();
            }
            return;
        }
        let mut tips = match self.tips.clone() {
            Some(t) => t,
            None if m.alt && !m.shift && !self.covered() => KeyTips::on_tabs(),
            None => return,
        };
        tips.typed.push_str(&key.to_uppercase());
        let left = tips.left(w, cx);
        // A letter that is on nothing does nothing. The text gets none of them.
        if left.is_empty() {
            if self.tips.is_some() {
                cx.stop_propagation();
            }
            return;
        }
        cx.stop_propagation();
        cx.notify();
        let Some((_, control)) = left.iter().find(|(code, _)| *code == tips.typed).cloned() else {
            if tips.deep() && !left.iter().all(|(_, c)| in_sight(c, &self.strip.at)) {
                let first = left[0].1.place;
                let all = left.iter().fold(first, |all, (_, c)| all.union(&c.place));
                self.strip.bring(if all.size.width < self.strip.at.bounds().size.width { all } else { first });
            }
            self.tips = Some(tips);
            return;
        };
        self.tips = None;
        match control.does {
            Does::Show(tab) => {
                self.show_tab(tab, cx);
                self.tabs[tab as usize].focus(w, cx);
                self.tips = Some(KeyTips::on(tab));
            }
            Does::Act(act) => self.run(&crate::act::Do(act), w, cx),
            Does::Focus(f) => {
                f.focus(w, cx);
                self.follow_focus(w, cx);
            }
            Does::Nothing => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::TABS;

    #[test]
    fn no_letters_begin_with_those_of_another() {
        let tabs = TABS.map(|t| t.0);
        for list in tabs.map(letters).into_iter().chain([TOP]) {
            for (i, (name, a)) in list.iter().enumerate() {
                for (other, b) in &list[i + 1..] {
                    // There is either one or the other.
                    if (*name, *other) != ("Styles", "All Styles") {
                        assert!(!a.starts_with(b) && !b.starts_with(a), "{name}: {a}, {other}: {b}");
                    }
                }
            }
        }
    }
}
