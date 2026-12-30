//! Every button of the ribbon and every choice in its lists, pressed in the window and looked up in
//! the saved file. Each test ends by comparing what it pressed with what the ribbon has, so that no
//! button can be added without saying here what it does.
mod util;
use gpui::{ClipboardItem, ScrollDelta, ScrollEvent, TestAppContext, point, px, size};
use std::collections::{BTreeMap, BTreeSet};
use util::*;
use write_app::{
    keytips::Controls,
    net::Places,
    spread::Zoom,
    theme::{on_page, theme},
    window::Shell,
};
use write_doc::package::Package;

/// Steps with “;” between them, and what the document has after the last one. A step is a button, a
/// choice in the list of one with “>” or something to write in a box with “=”. What is wanted may be in
/// another part of the file than the text, with “|” after its name, and with “!” it must not be there.
/// “?” asks for something in the window. Steps that begin with “keys” press these.
type Case = (&'static str, &'static str);

struct Hands {
    app: App,
    tab: &'static str,
    /// The keys that select what the next case is about.
    ready: &'static str,
    /// What was pressed, each with its choices.
    done: BTreeMap<String, BTreeSet<String>>,
    /// The buttons that open a list.
    lists: BTreeSet<String>,
}

impl Hands {
    fn new(tab: &'static str, mut app: App) -> Hands {
        app.tap(tab);
        Hands { app, tab, ready: "ctrl-a", done: BTreeMap::new(), lists: BTreeSet::new() }
    }

    fn press(&mut self, step: &'static str) {
        let app = &mut self.app;
        if let Some(keys) = step.strip_prefix("keys ") {
            return app.keys(keys);
        }
        if let Some((name, text)) = step.split_once(" = ") {
            app.tap(name);
            app.keys("ctrl-a");
            app.typed(text);
            app.keys("enter");
            self.done.entry(name.into()).or_default();
            return;
        }
        let (button, choice) = step.split_once(" > ").map_or((step, None), |(b, c)| (b, Some(c)));
        app.tap(button);
        let choices = self.done.entry(button.into()).or_default();
        if app.shell.read_with(&app.cx, |s, _| s.has_menu()).unwrap() {
            self.lists.insert(button.into());
        }
        if let Some(c) = choice {
            // A long list is scrolled to it.
            let list = app.shows("menu").then(|| app.place("menu"));
            let at = app.place(c).center();
            if let Some(list) = list.filter(|l| !l.contains(&at)) {
                let delta = ScrollDelta::Pixels(point(px(0.0), list.center().y - at.y));
                app.cx.simulate_event(ScrollEvent { position: list.center(), delta, ..Default::default() });
                app.cx.run_until_parked();
            }
            app.tap(c);
            choices.insert(c.into());
        }
    }

    fn has(&mut self, want: &'static str) -> bool {
        if let Some(name) = want.strip_prefix('?') {
            return self.app.shows(name);
        }
        let (part, want) = want.split_once('|').unwrap_or(("document.xml", want));
        let xml = self.part(part);
        match want.strip_prefix('!') {
            Some(w) => !xml.contains(w),
            None => xml.contains(want),
        }
    }

    /// A part of the saved file, or all whose names begin like this.
    fn part(&mut self, name: &str) -> String {
        if let Some(begin) = name.strip_suffix('*') {
            let file = Package::read(&self.app.session(|s| s.draft().save().unwrap())).unwrap();
            let names: Vec<_> = file.names().filter_map(|n| n.strip_prefix("word/")).collect();
            return names.iter().filter(|n| n.starts_with(begin)).map(|n| self.part(n)).collect();
        }
        self.app.part(&format!("word/{name}")).replace("w:", "").replace(" xml:space=\"preserve\"", "")
    }

    /// Goes through the cases. Each begins with the document as it was, and one step back undoes one press.
    fn all(&mut self, cases: impl IntoIterator<Item = Case>) {
        let start = self.part("document.xml");
        let mut wrong = vec![];
        for (steps, want) in cases {
            self.app.keys(self.ready);
            let parts: Vec<_> = steps.split("; ").collect();
            let (last, before) = parts.split_last().unwrap();
            before.iter().for_each(|s| self.press(s));
            if !want.starts_with('?') && self.has(want) {
                wrong.push(format!("{steps}: {want} is there already"));
            }
            let then = self.part("document.xml");
            self.press(last);
            if !self.has(want) {
                wrong.push(format!("{steps}: no {want} in {}", self.part("document.xml")));
            }
            if want.starts_with('?') {
                self.app.keys("escape escape");
            } else {
                self.app.keys("ctrl-z");
                if self.part("document.xml") != then {
                    wrong.push(format!("{steps}: one step back does not undo it"));
                }
            }
            while self.app.session(|s| s.can_undo()) && self.part("document.xml") != start {
                self.app.keys("ctrl-z");
            }
            assert_eq!(self.part("document.xml"), start, "{steps}");
            self.app.tap(self.tab);
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    fn names(&mut self, of: impl Fn(&Controls) -> &Vec<write_app::keytips::Control>) -> BTreeSet<String> {
        self.app.cx.update(|w, cx| of(Controls::of(w, cx).unwrap()).iter().map(|c| c.name.to_string()).collect())
    }

    /// Everything on the tab was pressed, and everything in its lists.
    fn nothing_is_left(&mut self) {
        let left: Vec<_> = self.names(|c| &c.ribbon).into_iter().filter(|n| !self.done.contains_key(n)).collect();
        assert!(left.is_empty(), "never pressed on {}: {left:?}", self.tab);
        // Some lists belong to two buttons.
        let mut lists: BTreeMap<BTreeSet<String>, BTreeSet<String>> = BTreeMap::new();
        for button in self.lists.clone() {
            let name = Box::leak(button.clone().into_boxed_str());
            if self.app.shows(name) {
                self.app.tap(name);
                lists.entry(self.names(|c| &c.menu)).or_default().extend(self.done[&button].clone());
                self.app.keys("escape");
            }
        }
        for (there, chosen) in lists {
            let left: Vec<_> = there.difference(&chosen).collect();
            assert!(!there.is_empty() && left.is_empty(), "never chosen on {}: {left:?}", self.tab);
        }
    }
}

const LETTERS: &[Case] = &[
    ("Bold", "<b/>"),
    ("Italic", "<i/>"),
    ("Underline", "<u val=\"single\"/>"),
    ("Strikethrough", "<strike/>"),
    ("Subscript", "<vertAlign val=\"subscript\"/>"),
    ("Superscript", "<vertAlign val=\"superscript\"/>"),
    ("Text Highlight Color", "<highlight val=\"yellow\"/>"),
    ("Font Color", "<color val=\"FF0000\"/>"),
    ("Increase Font Size", "<sz val=\"24\"/>"),
    ("Decrease Font Size", "<sz val=\"20\"/>"),
    ("Font = Arial", "ascii=\"Arial\""),
    ("Font Size = 30", "<sz val=\"60\"/>"),
    ("Font list > option Cambria", "ascii=\"Cambria\""),
    ("Font Size list > option 18", "<sz val=\"36\"/>"),
    ("Bold; Clear All Formatting", "!<b/>"),
    ("Kinds of Underline > Underline", "<u val=\"single\"/>"),
    ("Kinds of Underline > Words Only", "<u val=\"words\"/>"),
    ("Kinds of Underline > Double Underline", "<u val=\"double\"/>"),
    ("Kinds of Underline > Thick Underline", "<u val=\"thick\"/>"),
    ("Kinds of Underline > Dotted Underline", "<u val=\"dotted\"/>"),
    ("Kinds of Underline > Dashed Underline", "<u val=\"dash\"/>"),
    ("Kinds of Underline > Dot-Dash Underline", "<u val=\"dotDash\"/>"),
    ("Kinds of Underline > Wave Underline", "<u val=\"wave\"/>"),
    ("Underline; Kinds of Underline > No Underline", "!<u val"),
    ("Highlight Colors > Yellow", "<highlight val=\"yellow\"/>"),
    ("Highlight Colors > Green", "<highlight val=\"green\"/>"),
    ("Highlight Colors > Cyan", "<highlight val=\"cyan\"/>"),
    ("Highlight Colors > Magenta", "<highlight val=\"magenta\"/>"),
    ("Highlight Colors > Blue", "<highlight val=\"blue\"/>"),
    ("Highlight Colors > Red", "<highlight val=\"red\"/>"),
    ("Highlight Colors > Dark Blue", "<highlight val=\"darkBlue\"/>"),
    ("Highlight Colors > Dark Cyan", "<highlight val=\"darkCyan\"/>"),
    ("Highlight Colors > Dark Green", "<highlight val=\"darkGreen\"/>"),
    ("Highlight Colors > Dark Magenta", "<highlight val=\"darkMagenta\"/>"),
    ("Highlight Colors > Dark Red", "<highlight val=\"darkRed\"/>"),
    ("Highlight Colors > Dark Yellow", "<highlight val=\"darkYellow\"/>"),
    ("Highlight Colors > Dark Gray", "<highlight val=\"darkGray\"/>"),
    ("Highlight Colors > Light Gray", "<highlight val=\"lightGray\"/>"),
    ("Highlight Colors > Black", "<highlight val=\"black\"/>"),
    ("Highlight Colors > Red; Highlight Colors > No Color", "!<highlight"),
    ("Font Colors > Dark Red", "<color val=\"C00000\"/>"),
    ("Font Colors > Red", "<color val=\"FF0000\"/>"),
    ("Font Colors > Orange", "<color val=\"FFC000\"/>"),
    ("Font Colors > Yellow", "<color val=\"FFFF00\"/>"),
    ("Font Colors > Light Green", "<color val=\"92D050\"/>"),
    ("Font Colors > Green", "<color val=\"00B050\"/>"),
    ("Font Colors > Light Blue", "<color val=\"00B0F0\"/>"),
    ("Font Colors > Blue", "<color val=\"0070C0\"/>"),
    ("Font Colors > Dark Blue", "<color val=\"002060\"/>"),
    ("Font Colors > Purple", "<color val=\"7030A0\"/>"),
    ("Font Colors > Red; Font Colors > Automatic", "!<color"),
    ("Change Case > UPPERCASE", "<t>TIDE</t>"),
    ("Change Case > lowercase", "<t>tide</t>"),
    ("Change Case > tOGGLE cASE", "<t>tIDE</t>"),
    ("Change Case > UPPERCASE; Change Case > Sentence case.", "<t>Tide</t>"),
    ("Change Case > UPPERCASE; Change Case > Capitalize Each Word", "<t>Tide</t>"),
    ("Font Settings", "?Preview of the letters"),
];

/// The colours of the theme, worked out apart from Write: each with the same hue, and as much lighter or
/// darker as its name says.
const PALETTE: &[(&str, &str)] = &[
    ("Background 1", "FFFFFF"),
    ("Background 1, Darker 5%", "F2F2F2"),
    ("Background 1, Darker 15%", "D9D9D9"),
    ("Background 1, Darker 25%", "BFBFBF"),
    ("Background 1, Darker 35%", "A6A6A6"),
    ("Background 1, Darker 50%", "808080"),
    ("Text 1", "000000"),
    ("Text 1, Lighter 50%", "808080"),
    ("Text 1, Lighter 35%", "595959"),
    ("Text 1, Lighter 25%", "404040"),
    ("Text 1, Lighter 15%", "262626"),
    ("Text 1, Lighter 5%", "0D0D0D"),
    ("Background 2", "E8ECF6"),
    ("Background 2, Darker 10%", "C6D0E9"),
    ("Background 2, Darker 25%", "92A5D4"),
    ("Background 2, Darker 50%", "4361AC"),
    ("Background 2, Darker 75%", "223156"),
    ("Background 2, Darker 90%", "0D1322"),
    ("Text 2", "1B2A52"),
    ("Text 2, Lighter 80%", "C3CEEB"),
    ("Text 2, Lighter 60%", "869CD7"),
    ("Text 2, Lighter 40%", "4A6BC3"),
    ("Text 2, Darker 25%", "141F3E"),
    ("Text 2, Darker 50%", "0E1529"),
    ("Accent 1", "1F3FA8"),
    ("Accent 1, Lighter 80%", "CAD4F5"),
    ("Accent 1, Lighter 60%", "96AAEC"),
    ("Accent 1, Lighter 40%", "617FE2"),
    ("Accent 1, Darker 25%", "172F7E"),
    ("Accent 1, Darker 50%", "101F54"),
    ("Accent 2", "0B7AA6"),
    ("Accent 2, Lighter 80%", "C1EAFB"),
    ("Accent 2, Lighter 60%", "82D6F7"),
    ("Accent 2, Lighter 40%", "44C1F3"),
    ("Accent 2, Darker 25%", "085B7C"),
    ("Accent 2, Darker 50%", "053D53"),
    ("Accent 3", "0C7A5B"),
    ("Accent 3, Lighter 80%", "BBF8E7"),
    ("Accent 3, Lighter 60%", "76F2CF"),
    ("Accent 3, Lighter 40%", "32EBB7"),
    ("Accent 3, Darker 25%", "095C44"),
    ("Accent 3, Darker 50%", "063D2E"),
    ("Accent 4", "C96A0A"),
    ("Accent 4, Lighter 80%", "FCE1C6"),
    ("Accent 4, Lighter 60%", "F9C38D"),
    ("Accent 4, Lighter 40%", "F6A654"),
    ("Accent 4, Darker 25%", "975008"),
    ("Accent 4, Darker 50%", "643505"),
    ("Accent 5", "C81E4D"),
    ("Accent 5, Lighter 80%", "F8CEDA"),
    ("Accent 5, Lighter 60%", "F09EB4"),
    ("Accent 5, Lighter 40%", "E96D8F"),
    ("Accent 5, Darker 25%", "96173A"),
    ("Accent 5, Darker 50%", "640F26"),
    ("Accent 6", "6A3FBF"),
    ("Accent 6, Lighter 80%", "E1D8F2"),
    ("Accent 6, Lighter 60%", "C3B2E6"),
    ("Accent 6, Lighter 40%", "A68BD9"),
    ("Accent 6, Darker 25%", "4F2F8F"),
    ("Accent 6, Darker 50%", "352060"),
];

/// The lists of colours, and what stands before the colour in the file.
const COLOURED: [(&str, &str); 2] = [("Font Colors", "<color val=\""), ("Shading Colors", " fill=\"")];

/// Whether two colours are as good as the same.
fn alike(a: &str, b: &str) -> bool {
    let parts = |hex: &str| [0, 2, 4].map(|i| hex.get(i..i + 2).and_then(|h| i32::from_str_radix(h, 16).ok()));
    parts(a).into_iter().zip(parts(b)).all(|(a, b)| a.zip(b).is_some_and(|(a, b)| (a - b).abs() <= 1))
}

fn colours(h: &mut Hands) {
    for (list, before) in COLOURED {
        for (name, want) in PALETTE {
            h.app.keys("ctrl-a");
            h.press(leak(format!("{list} > {name}")));
            let xml = h.part("document.xml");
            let at = xml.find(before).unwrap_or_else(|| panic!("{list}, {name}: {xml}")) + before.len();
            assert!(alike(&xml[at..at + 6], want), "{list}, {name}: {want}, but {}", &xml[at..at + 6]);
            h.app.keys("ctrl-z");
        }
        h.press(list);
        h.press("Color code = 1b2a52");
        assert!(h.has(leak(format!("{before}1B2A52\""))), "{list}");
        h.app.keys("ctrl-z");
        h.done.get_mut(list).unwrap().insert("Color code".into());
    }
}

const PARAGRAPHS: &[Case] = &[
    ("Center; Align Left", "!<jc"),
    ("Center", "<jc val=\"center\"/>"),
    ("Align Right", "<jc val=\"right\"/>"),
    ("Justify", "<jc val=\"both\"/>"),
    ("Increase Indent", "<ind left=\"720\"/>"),
    ("Increase Indent; Decrease Indent", "!<ind"),
    ("Right-to-Left Text Direction", "<bidi/>"),
    ("Right-to-Left Text Direction; Left-to-Right Text Direction", "!<bidi/>"),
    ("Line and Paragraph Spacing > 1.0", "line=\"240\""),
    ("Line and Paragraph Spacing > 1.15", "line=\"276\""),
    ("Line and Paragraph Spacing > 1.5", "line=\"360\""),
    ("Line and Paragraph Spacing > 2.0", "line=\"480\""),
    ("Line and Paragraph Spacing > 2.5", "line=\"600\""),
    ("Line and Paragraph Spacing > 3.0", "line=\"720\""),
    ("Line and Paragraph Spacing > Add Space Before Paragraph", "before=\"240\""),
    (
        "Line and Paragraph Spacing > Add Space Before Paragraph; \
         Line and Paragraph Spacing > Remove Space Before Paragraph",
        "!before=\"240\"",
    ),
    ("Line and Paragraph Spacing > Remove Space After Paragraph", "after=\"0\""),
    (
        "Line and Paragraph Spacing > Remove Space After Paragraph; \
         Line and Paragraph Spacing > Add Space After Paragraph",
        "after=\"240\"",
    ),
    ("Line and Paragraph Spacing > Line Spacing Options…", "?Done"),
    ("Line Spacing", "?Line Spacing Options…"),
    ("Paragraph Settings", "?Preview of the paragraph between two others"),
    ("Shading; Shading Colors > No Color", "!<shd"),
    ("Shading Colors > Dark Red", "fill=\"C00000\""),
    ("Shading Colors > Red", "fill=\"FF0000\""),
    ("Shading Colors > Orange", "fill=\"FFC000\""),
    ("Shading Colors > Yellow", "fill=\"FFFF00\""),
    ("Shading Colors > Light Green", "fill=\"92D050\""),
    ("Shading Colors > Green", "fill=\"00B050\""),
    ("Shading Colors > Light Blue", "fill=\"00B0F0\""),
    ("Shading Colors > Blue", "fill=\"0070C0\""),
    ("Shading Colors > Dark Blue", "fill=\"002060\""),
    ("Shading Colors > Purple", "fill=\"7030A0\""),
    ("Shading Colors > Purple; keys ctrl-z; Shading", "<shd fill=\"7030A0\""),
    ("Borders", "<pBdr><bottom "),
    ("Kinds of Borders > Bottom Border", "<pBdr><bottom "),
    ("Kinds of Borders > Bottom Border; Kinds of Borders > Bottom Border", "!<pBdr>"),
    ("Kinds of Borders > Top Border", "<pBdr><top "),
    ("Kinds of Borders > Left Border", "<pBdr><left "),
    ("Kinds of Borders > Right Border", "<pBdr><right "),
    ("Kinds of Borders > All Borders", "<right "),
    ("Kinds of Borders > Outside Borders", "<right "),
    ("Kinds of Borders > Top Border; Kinds of Borders > No Border", "!<pBdr>"),
    ("Kinds of Borders > Horizontal Line", " o:hr=\"t\""),
    ("Kinds of Borders > Borders and Shading…", "?Preview of the borders"),
    ("keys end; keys enter; keys e b b; Sort…", "?Preview of the order"),
    ("Heading 1", "<pStyle val=\"Heading1\"/>"),
    ("Heading 2", "<pStyle val=\"Heading2\"/>"),
    ("No Spacing", "<pStyle val=\"NoSpacing\"/>"),
    ("Heading 1; Normal", "!<pStyle"),
];

fn leak(name: String) -> &'static str {
    Box::leak(name.into_boxed_str())
}

fn written(cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    app.typed("Tide");
    app
}

/// The format and the text of the first level of the list that the paragraph is in.
fn level(h: &mut Hands) -> Option<(String, String)> {
    let after = |xml: &str, mark: &str| Some(xml[xml.find(mark)? + mark.len()..].to_string());
    let value = |xml: &str, mark: &str| Some(after(xml, mark)?.split('"').next()?.to_string());
    let id = value(&h.part("document.xml"), "<numId val=\"")?;
    let all = h.part("numbering.xml");
    let of = value(&after(&all, &format!("<num numId=\"{id}\""))?, "<abstractNumId val=\"")?;
    let list = after(&all, &format!("<abstractNum abstractNumId=\"{of}\""))?;
    let first = after(&list, "<lvl ilvl=\"0\"")?;
    Some((value(&first, "<numFmt val=\"")?, value(&first, "<lvlText val=\"")?))
}

/// Each with what the paragraph begins with.
const LISTS: &[(&str, &str, &str)] = &[
    ("Bullets", "bullet", "\u{F0B7}"),
    ("Numbering", "decimal", "%1."),
    ("Multilevel List", "decimal", "%1."),
    ("Kinds of Bullets > Bullet 1", "bullet", "\u{F0B7}"),
    ("Kinds of Bullets > Bullet 2", "bullet", "o"),
    ("Kinds of Bullets > Bullet 3", "bullet", "\u{F0A7}"),
    ("Kinds of Bullets > Bullet 4", "bullet", "\u{F076}"),
    ("Kinds of Bullets > Bullet 5", "bullet", "\u{F0D8}"),
    ("Kinds of Bullets > Bullet 6", "bullet", "\u{F0FC}"),
    ("Kinds of Bullets > Bullet 7", "bullet", "\u{F0E0}"),
    ("Kinds of Bullets > Bullet 8", "bullet", "–"),
    ("Kinds of Numbers > Numbers 1. 2.", "decimal", "%1."),
    ("Kinds of Numbers > Numbers 1) 2)", "decimal", "%1)"),
    ("Kinds of Numbers > Numbers I. II.", "upperRoman", "%1."),
    ("Kinds of Numbers > Numbers A. B.", "upperLetter", "%1."),
    ("Kinds of Numbers > Numbers a) b)", "lowerLetter", "%1)"),
    ("Kinds of Numbers > Numbers a. b.", "lowerLetter", "%1."),
    ("Kinds of Numbers > Numbers i. ii.", "lowerRoman", "%1."),
    ("Kinds of Multilevel Lists > Levels 1) a)", "decimal", "%1)"),
    ("Kinds of Multilevel Lists > Levels 1. 1.1.", "decimal", "%1."),
    ("Kinds of Multilevel Lists > Levels I. A.", "upperRoman", "%1."),
];

const CHAPTERS: &[Case] = &[
    ("Kinds of Multilevel Lists > Chapters 1, 1.1", "numbering*|<lvlText val=\"%1.%2\"/>"),
    ("Kinds of Multilevel Lists > Chapters Chapter 1, 1.1", "numbering*|<lvlText val=\"Chapter %1\"/>"),
    ("Kinds of Multilevel Lists > Chapters BAB I, 1.1", "numbering*|<isLgl/>"),
    ("Kinds of Multilevel Lists > Chapters BAB I, A.", "numbering*|<lvlText val=\"BAB %1\"/>"),
    ("Kinds of Multilevel Lists > Chapters Article I., Section 1.01", "numbering*|<lvlText val=\"Article %1.\"/>"),
    ("Kinds of Multilevel Lists > Chapters I., A.", "numbering*|<numFmt val=\"upperRoman\"/>"),
    (
        "Kinds of Multilevel Lists > Chapters 1, 1.1; Kinds of Multilevel Lists > No Chapter Numbers",
        "numbering*|!<pStyle",
    ),
    ("Kinds of Multilevel Lists > Customize Chapter Numbers…", "?Level 9"),
    ("Kinds of Multilevel Lists > Define Multilevel List…", "?Level 9"),
];

/// Steps that lead to something else than another look of the text, done by hand in `home`.
fn commands(h: &mut Hands) {
    h.press("Select All");
    assert_eq!(h.app.chosen(), "Tide");
    h.press("Copy");
    let taken = |h: &mut Hands| h.app.cx.read_from_clipboard().and_then(|c| c.text()).unwrap();
    assert_eq!(taken(h), "Tide");
    h.app.cx.write_to_clipboard(ClipboardItem::new_string("Ebb".into()));
    h.press("Paste");
    assert_eq!(h.app.text(), "Ebb");
    h.press("Undo");
    assert_eq!(h.app.text(), "Tide");
    h.press("Redo");
    assert_eq!(h.app.text(), "Ebb");
    h.press("Select All");
    h.press("Cut");
    assert_eq!((h.app.text(), taken(h)), (String::new(), "Ebb".into()));
    h.press("Undo");
    h.press("Undo");
    assert_eq!(h.app.text(), "Tide");
    // What the signs look like is tested with those.
    for on in [true, false] {
        h.press("Formatting Marks");
        assert_eq!(h.app.desk(|d| d.shows_signs()), on);
    }
    // Where the look goes is tested with the mouse.
    h.press("Format Painter");
    h.app.keys("escape");
    for (button, there) in [("Find", false), ("Replace", true)] {
        h.press(button);
        assert!(h.app.shows("Close Find"), "{button}");
        assert_eq!(h.app.shows("Replace with"), there, "{button}");
        h.app.keys("escape");
    }
}

const STYLES: &[Case] = &[
    ("All Styles > No Spacing", "<pStyle val=\"NoSpacing\"/>"),
    ("All Styles > Heading 1", "<pStyle val=\"Heading1\"/>"),
    ("All Styles > Heading 2", "<pStyle val=\"Heading2\"/>"),
    ("All Styles > Heading 3", "<pStyle val=\"Heading3\"/>"),
    ("All Styles > Heading 4", "<pStyle val=\"Heading4\"/>"),
    ("All Styles > Heading 5", "<pStyle val=\"Heading5\"/>"),
    ("All Styles > Heading 6", "<pStyle val=\"Heading6\"/>"),
    ("All Styles > Title", "<pStyle val=\"Title\"/>"),
    ("All Styles > Subtitle", "<pStyle val=\"Subtitle\"/>"),
    ("All Styles > Quote", "<pStyle val=\"Quote\"/>"),
    ("All Styles > List Paragraph", "<pStyle val=\"ListParagraph\"/>"),
    ("All Styles > Caption", "<pStyle val=\"Caption\"/>"),
    ("All Styles > Header", "<pStyle val=\"Header\"/>"),
    ("All Styles > Footer", "<pStyle val=\"Footer\"/>"),
    ("All Styles > Strong", "<rStyle val=\"Strong\"/>"),
    ("All Styles > Emphasis", "<rStyle val=\"Emphasis\"/>"),
    ("All Styles > Hyperlink", "<rStyle val=\"Hyperlink\"/>"),
    ("Heading 1; All Styles > Normal", "!<pStyle"),
    ("Italic; All Styles > Clear All Formatting", "!<i/>"),
    ("Bold; All Styles > Update Normal to Match Selection", "!<b/>"),
    ("All Styles > Modify Normal…", "?Done"),
    ("All Styles > New Style…", "?Done"),
];

#[gpui::test]
fn home(cx: &mut TestAppContext) {
    let mut h = Hands::new("Home tab", written(cx));
    h.all(LETTERS.iter().chain(PARAGRAPHS).copied());
    for (steps, format, text) in LISTS {
        h.app.keys("ctrl-a");
        h.press(steps);
        assert_eq!(level(&mut h), Some((format.to_string(), text.to_string())), "{steps}");
        // From the list where it came from, or with the button itself.
        match steps.split_once(" > ") {
            Some(("Kinds of Bullets", _)) => h.press("Kinds of Bullets > No List"),
            Some(("Kinds of Numbers", _)) => h.press("Kinds of Numbers > No List"),
            Some(_) => h.press("Kinds of Multilevel Lists > No List"),
            None => h.press(steps),
        }
        assert_eq!(level(&mut h), None, "{steps}");
        h.app.keys("ctrl-z ctrl-z");
    }
    h.all(STYLES.iter().chain(CHAPTERS).copied());
    colours(&mut h);
    commands(&mut h);
    h.nothing_is_left();
}

const INSERTS: &[Case] = &[
    ("Page Break", "<br type=\"page\"/>"),
    ("Blank Page", "<br type=\"page\"/>"),
    ("Page Number > Page Number at the Caret", "<instrText> PAGE </instrText>"),
    ("Page Number > Number of Pages at the Caret", "<instrText> NUMPAGES </instrText>"),
    ("Page Number > Format Page Numbers…", "?Done"),
    ("Page Number > Top Left", "header*| PAGE "),
    ("Page Number > Top Center", "header*|<jc val=\"center\"/>"),
    ("Page Number > Top Right", "header*|<jc val=\"right\"/>"),
    ("Page Number > Bottom Left", "footer*| PAGE "),
    ("Page Number > Bottom Center", "footer*|<jc val=\"center\"/>"),
    ("Page Number > Bottom Right", "footer*|<jc val=\"right\"/>"),
    ("Page Number > Top Left; Page Number > Remove Page Numbers", "header*|! PAGE "),
    ("Header", "<headerReference type=\"default\""),
    ("Footer", "<footerReference type=\"default\""),
    ("Table > Insert Table…", "?Done"),
    ("Link…", "?This Document"),
    ("Bookmark…", "?Bookmark name"),
    ("Cross-reference…", "?Refer to"),
    ("Qur’an Verse…", "?Find a verse"),
    ("Transliteration", "?Close Transliteration"),
];

/// The first of them do something only in a table of contents.
const REFERENCES: &[Case] = &[
    ("Table of Contents > Contents with a Title", "<pStyle val=\"TOCHeading\"/>"),
    ("Table of Contents > Contents without a Title", "TOC \\o \"1-3\" \\h \\z \\u"),
    ("Table of Contents > Custom Table of Contents…", "?Levels"),
    ("Add Text > Level 1", "<pStyle val=\"Heading1\"/>"),
    ("Add Text > Level 2", "<pStyle val=\"Heading2\"/>"),
    ("Add Text > Level 3", "<pStyle val=\"Heading3\"/>"),
    ("Add Text > Level 1; Add Text > Not Shown", "!<pStyle"),
    ("Insert Footnote", "<footnoteReference id=\"1\"/>"),
    ("Insert Endnote", "<endnoteReference id=\"1\"/>"),
    ("Own Mark…", "?Dagger"),
    ("Note Options…", "?Line above"),
    ("Insert Caption…", "?Label"),
    ("Table of Figures…", "?Captions with the label"),
    ("Cross-reference…", "?Refer to"),
    ("Insert Citation…", "?Find a source"),
    ("Sources…", "?New Source…"),
    ("Citation Style…", "?Load Style File…"),
    ("Bibliography > References", "<t>References</t>"),
    ("Bibliography > Bibliography", "<t>Bibliography</t>"),
    ("Bibliography > Works Cited", "<t>Works Cited</t>"),
    ("Bibliography > Daftar Pustaka", "<t>Daftar Pustaka</t>"),
    ("Bibliography > Without a Title", "ADDIN ZOTERO_BIBL"),
    ("Mark Entry…", "?Main entry"),
    ("Insert Index…", "?Blank Lines"),
    ("Mark Citation…", "?Short citation"),
    ("Table of Authorities…", "?Original formatting"),
];

#[gpui::test]
fn insert(cx: &mut TestAppContext) {
    let mut h = Hands::new("Insert tab", written(cx));
    h.all(INSERTS.iter().copied());
    h.press("Picture…");
    assert!(h.app.cx.did_prompt_for_paths());
    let start = h.part("document.xml");
    for (columns, rows) in (1..=10).flat_map(|c| (1..=8).map(move |r| (c, r))) {
        h.press(leak(format!("Table > {columns} × {rows} Table")));
        let xml = h.part("document.xml");
        let n = |what| xml.matches(what).count();
        assert_eq!((n("<gridCol "), n("<tr>"), n("<tc>")), (columns, rows, columns * rows));
        h.app.keys("ctrl-z");
        assert_eq!(h.part("document.xml"), start, "{columns} × {rows}: one step back does not undo it");
        h.app.tap(h.tab);
    }
    h.nothing_is_left();
}

#[gpui::test]
fn references(cx: &mut TestAppContext) {
    let mut h = Hands::new("References tab", written(cx));
    h.app.widen();
    h.all(REFERENCES.iter().copied());
    // The rest is for a table that is there.
    h.press("Add Text > Level 1");
    h.app.keys("ctrl-home");
    h.press("Table of Contents > Contents without a Title");
    h.app.keys("ctrl-end");
    h.app.typed(" and ebb");
    h.app.keys("ctrl-home");
    h.press("Update Table");
    assert!(h.app.text().starts_with("Tide and ebb"), "{:?}", h.app.text());
    h.press("Table of Contents > Change This Table…");
    assert!(h.app.shows("Levels"));
    h.app.keys("escape");
    h.press("Table of Contents > Remove This Table");
    assert_eq!(h.app.text(), "Tide and ebb");
    // So is the rest about notes.
    let inside = |h: &mut Hands| h.app.session(|s| s.snapshot().note_with(s.selection().head.para).is_some());
    for (key, text) in [("ctrl-alt-f", "one"), ("ctrl-alt-f", "two"), ("ctrl-alt-d", "three")] {
        h.app.keys(key);
        h.app.typed(text);
        assert!(inside(&mut h));
        h.press("Back to Text");
        assert!(!inside(&mut h));
        h.app.keys("ctrl-right");
    }
    let here = |h: &mut Hands| h.app.session(|s| s.note_here().map(|n| s.snapshot().note_says(&n).unwrap()));
    let steps = [
        // The caret is at the mark of the first one.
        ("Next Footnote > Next Footnote", "two"),
        ("Next Footnote > Previous Footnote", "one"),
        ("Next Footnote > Next Endnote", "three"),
        ("Next Footnote > Previous Endnote", "three"),
    ];
    h.app.keys("ctrl-home");
    for (step, want) in steps {
        h.press(step);
        assert_eq!(here(&mut h).as_deref(), Some(want), "{step}");
    }
    h.press("Show Note");
    assert!(inside(&mut h));
    h.press("Back to Text");
    let count = |h: &mut Hands| {
        let xml = h.part("document.xml");
        ["<footnoteReference ", "<endnoteReference "].map(|n| xml.matches(n).count())
    };
    let kinds = [
        ("Convert Notes > Swap Footnotes and Endnotes", [1, 2]),
        ("Convert Notes > All Footnotes to Endnotes", [0, 3]),
        ("Convert Notes > All Endnotes to Footnotes", [3, 0]),
    ];
    for (step, want) in kinds {
        h.press(step);
        assert_eq!(count(&mut h), want, "{step}");
    }
    // And about citations. No Zotero is open here.
    h.app.cx.update(|_, cx| cx.set_global(Places { zotero: "http://127.0.0.1:9".into(), doi: String::new() }));
    for step in [
        "Zotero > Add or Edit Citation…",
        "Zotero > Add or Edit Bibliography…",
        "Zotero > Refresh",
        "Zotero > Document Preferences…",
    ] {
        h.app.keys("ctrl-home");
        h.press(step);
        while h.app.shows("zotero") {
            std::thread::sleep(std::time::Duration::from_millis(3));
            h.app.cx.run_until_parked();
        }
        assert!(h.app.problem().is_some_and(|p| p.starts_with("Zotero is not open")), "{step}");
    }
    let bib = b"@book{poe, author = {Edgar Allan Poe}, title = {The Raven}, year = 1845}";
    h.app.desk(|d| {
        let mut s = d.session().borrow_mut();
        s.import_sources(bib).unwrap();
        let key = s.sources()[0].key.clone();
        s.cite(&[write_cite::Cite::of(&key)]).unwrap();
        let mut poe = s.sources().remove(0);
        poe.data.insert("issued".into(), serde_json::json!({ "date-parts": [[1846]] }));
        s.put_source(Some(&poe.key), &poe.data).unwrap();
    });
    h.press("Bibliography > Update Citations and Bibliography");
    assert!(h.app.text().contains("(Poe, 1846)"), "{:?}", h.app.text());
    h.app.keys("ctrl-home ctrl-right");
    h.press("Edit Citation…");
    assert!(h.app.shows("Change"));
    h.app.keys("escape");
    // And about marks and the lists that are made of them.
    h.press("Mark from File…");
    assert!(h.app.cx.did_prompt_for_paths());
    for (mark, field, list, verb, update) in [
        ("Mark Entry…", "Main entry", "Insert Index…", "Change Index…", "Update Index"),
        ("Mark Citation…", "Citation", "Table of Authorities…", "Table of Authorities…", "Update Authorities"),
    ] {
        h.app.keys("ctrl-home");
        h.press(mark);
        h.app.tap(field);
        h.app.typed("Tides");
        if h.app.shows("Short citation") {
            h.app.tap("Short citation");
            h.app.typed("Tides");
        }
        h.app.tap("Mark");
        h.app.keys("ctrl-end");
        h.press(list);
        h.app.tap("Insert");
        h.app.keys("up");
        assert!(
            h.app.session(|s| s.list_here()).is_some_and(|l| l != write_session::Listing::Contents),
            "{:?}",
            h.app.text()
        );
        h.press(verb);
        h.app.tap("Change");
        let before = h.app.text();
        h.press(update);
        assert_eq!(h.app.text(), before);
    }
    h.nothing_is_left();
}

const LAYOUTS: &[Case] = &[
    ("Margins > Narrow", "<pgMar top=\"720\" right=\"720\" bottom=\"720\" left=\"720\""),
    ("Margins > Moderate", "<pgMar top=\"1440\" right=\"1080\" bottom=\"1440\" left=\"1080\""),
    ("Margins > Wide", "<pgMar top=\"1440\" right=\"2880\" bottom=\"1440\" left=\"2880\""),
    ("Margins > Thesis", "<pgMar top=\"2268\" right=\"1701\" bottom=\"1701\" left=\"2268\""),
    ("Margins > Mirrored", "<pgMar top=\"1440\" right=\"1440\" bottom=\"1440\" left=\"1800\""),
    ("Margins > Narrow; Margins > Normal", "<pgMar top=\"1440\" right=\"1440\" bottom=\"1440\" left=\"1440\""),
    ("Margins > Custom Margins…", "?Done"),
    ("Orientation > Landscape", "<pgSz w=\"16838\" h=\"11906\" orient=\"landscape\"/>"),
    ("Orientation > Landscape; Orientation > Portrait", "<pgSz w=\"11906\" h=\"16838\"/>"),
    ("Orientation > Only the Selected Text", "<pgSz w=\"16838\" h=\"11906\" orient=\"landscape\"/>"),
    ("Orientation > From Here On", "<pgSz w=\"16838\" h=\"11906\" orient=\"landscape\"/>"),
    ("Columns > Two", "<cols space=\"720\" num=\"2\"/>"),
    ("Columns > Three", "<cols space=\"720\" num=\"3\"/>"),
    ("Columns > Left", "<col w=\"2529\" space=\"720\"/><col w=\"5777\"/>"),
    ("Columns > Right", "<col w=\"5777\" space=\"720\"/><col w=\"2529\"/>"),
    ("Columns > Two; Columns > One", "<cols space=\"720\"/>"),
    ("Columns > More Columns…", "?Done"),
    ("Breaks > Page Break", "<br type=\"page\"/>"),
    ("Breaks > Column Break", "<br type=\"column\"/>"),
    ("Breaks > Next Page", "<pPr><sectPr"),
    ("Breaks > Continuous", "<type val=\"continuous\"/>"),
    ("Breaks > Even Page", "<type val=\"evenPage\"/>"),
    ("Breaks > Odd Page", "<type val=\"oddPage\"/>"),
    ("Page Borders…", "?Done"),
    ("Size > Letter", "<pgSz w=\"12240\" h=\"15840\"/>"),
    ("Size > Legal", "<pgSz w=\"12240\" h=\"20160\"/>"),
    ("Size > Executive", "<pgSz w=\"10440\" h=\"15120\"/>"),
    ("Size > Tabloid", "<pgSz w=\"15840\" h=\"24480\"/>"),
    ("Size > A3", "<pgSz w=\"16838\" h=\"23811\"/>"),
    ("Size > A3; Size > A4", "<pgSz w=\"11906\" h=\"16838\"/>"),
    ("Size > A5", "<pgSz w=\"8391\" h=\"11906\"/>"),
    ("Size > B4 (JIS)", "<pgSz w=\"14570\" h=\"20636\"/>"),
    ("Size > B5 (JIS)", "<pgSz w=\"10319\" h=\"14571\"/>"),
    ("Size > F4", "<pgSz w=\"12189\" h=\"18709\"/>"),
    ("Size > Folio", "<pgSz w=\"12240\" h=\"18720\"/>"),
    ("Size > More Paper Sizes…", "?Done"),
    ("Page Setup…", "?Done"),
    ("Paragraph…", "?Done"),
    ("Indent Left = 1 in", "<ind left=\"1440\"/>"),
    ("Indent Right = 1 in", "<ind right=\"1440\"/>"),
    ("Indent Left up", "<ind left=\"57\"/>"),
    ("Indent Left down", "<ind left=\"-57\"/>"),
    ("Indent Right up", "<ind right=\"57\"/>"),
    ("Indent Right down", "<ind right=\"-57\"/>"),
    ("Spacing Before up", "before=\"120\""),
    ("Spacing Before up; Spacing Before down", "!before=\"120\""),
    ("Spacing After up", "after=\"240\""),
    ("Spacing After down", "after=\"120\""),
    ("Spacing Before = 18 pt", "before=\"360\""),
    ("Spacing After = 18 pt", "after=\"360\""),
];

#[gpui::test]
fn layout(cx: &mut TestAppContext) {
    let mut h = Hands::new("Layout tab", written(cx));
    h.all(LAYOUTS.iter().copied());
    h.nothing_is_left();
}

#[gpui::test]
fn review(cx: &mut TestAppContext) {
    let mut h = Hands::new("Review tab", written(cx));
    h.all([
        ("Check Spelling", "?Close Spelling"),
        ("Mark Mistakes > Not in This Document", "settings.xml|<hideSpellingErrors/>"),
        ("Dictionary…", "?Your words"),
        ("Language…", "?Detect the language"),
    ]);
    h.press("Mark Mistakes > Never");
    h.press("Mark Mistakes > As You Type");
    h.nothing_is_left();
}

#[gpui::test]
fn view(cx: &mut TestAppContext) {
    let mut h = Hands::new("View tab", start(Some(sample()), cx));
    let scale = |h: &mut Hands| h.app.view().1;
    h.press("Zoom In");
    assert_eq!(scale(&mut h), 1.1);
    h.press("Zoom Out");
    h.press("Zoom Out");
    assert_eq!(scale(&mut h), 0.9);
    h.press("100%");
    assert_eq!(scale(&mut h), 1.0);
    for (button, zoom) in [("One Page", Zoom::Page), ("Multiple Pages", Zoom::Many), ("Page Width", Zoom::Width)] {
        h.press(button);
        assert_eq!(h.app.desk(|d| d.zoom()), zoom);
        assert_ne!(scale(&mut h), 1.0, "{button}");
    }
    let wide = |h: &mut Hands| h.app.desk(|d| d.scale());
    let with = wide(&mut h);
    h.press("Navigation Pane");
    assert!(wide(&mut h) > with, "the pages have more room");
    h.press("Navigation Pane");
    assert_eq!(wide(&mut h), with);
    h.press("Ruler");
    assert!(h.app.shows("Horizontal Ruler"));
    h.press("Ruler");
    assert!(!h.app.shows("Horizontal Ruler"));
    h.press("Structure");
    assert!(h.app.shows("Section 1"));
    h.press("Structure");
    assert!(!h.app.shows("Section 1"));
    for (choice, dark) in [
        ("Appearance > Dark", true),
        ("Appearance > Light", false),
        ("Appearance > Dark", true),
        ("Appearance > System", false),
    ] {
        h.press(choice);
        assert_eq!(theme().dark, dark, "{choice}");
    }
    let high = |h: &mut Hands| f32::from(h.app.place("Structure").size.height);
    h.app.cx.simulate_resize(size(px(2400.0), px(1300.0)));
    let usual = high(&mut h);
    for (choice, much) in [
        ("Appearance > 110 Percent", 1.1),
        ("Appearance > 125 Percent", 1.25),
        ("Appearance > 150 Percent", 1.5),
        ("Appearance > 175 Percent", 1.75),
        ("Appearance > 200 Percent", 2.0),
        ("Appearance > As in System", 1.0),
        ("Appearance > 100 Percent", 1.0),
    ] {
        h.press(choice);
        assert!((high(&mut h) / usual - much).abs() < 0.02, "{choice}");
    }
    h.press("Appearance > Dark");
    h.press("Dark Page");
    assert!(on_page().dark);
    h.press("Dark Page");
    assert!(!on_page().dark && theme().dark);
    h.nothing_is_left();
}

#[gpui::test]
fn file(cx: &mut TestAppContext) {
    let mut h = Hands::new("File tab", written(cx));
    h.press("Save As");
    let file = h.app.folder.at("tide.docx");
    h.app.choose_new(file.clone());
    assert_eq!(text_of(&file), "Tide");
    h.app.typed("s come in");
    h.press("Save");
    assert_eq!(text_of(&file), "Tides come in");
    h.press("Export PDF");
    h.app.tap("Export");
    let pdf = h.app.folder.at("tide.pdf");
    h.app.choose_new(pdf.clone());
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF-"));
    h.press("New");
    assert_eq!(h.app.windows(), 2);
    h.press("Open");
    assert!(h.app.cx.did_prompt_for_paths());
    // What was saved is offered from now on.
    let recent = format!("Open {}", file.display());
    assert!(h.app.shows(Box::leak(recent.clone().into_boxed_str())), "{recent}");
    h.press("Save As");
    let second = h.app.folder.at("ebb.docx");
    h.app.choose_new(second.clone());
    h.app.typed(", and go out");
    h.press(Box::leak(recent.into_boxed_str()));
    let open: Vec<_> = h.app.cx.windows().into_iter().filter_map(|w| w.downcast::<Shell>()).collect();
    let texts =
        open.iter().map(|w| w.read_with(&h.app.cx, |s, cx| s.desk().map(|d| lines(&d.read(cx).session().borrow()))));
    assert_eq!(texts.into_iter().next_back().unwrap().unwrap().unwrap(), "Tides come in");
    // The one that is open here already stays as it is.
    h.press(Box::leak(format!("Open {}", second.display()).into_boxed_str()));
    assert_eq!((h.app.windows(), h.app.text()), (3, "Tides come in, and go out".into()));
    h.nothing_is_left();
}

/// While a header is being written. The document itself has nothing of it but its options.
#[gpui::test]
fn header(cx: &mut TestAppContext) {
    let mut app = written(cx);
    app.tap("Insert tab");
    app.tap("Header");
    let mut h = Hands::new("Header & Footer tab", app);
    let there = |h: &mut Hands, footer: bool| {
        let now = h.app.session(|s| s.margin().map(|m| m.footer));
        assert_eq!(now, Some(footer));
    };
    there(&mut h, false);
    h.app.typed("Coast");
    assert!(h.part("header1.xml").contains("<t>Coast</t>"));
    h.press("Go to Footer");
    there(&mut h, true);
    h.press("Go to Header");
    there(&mut h, false);
    h.press("Page Number > Page Number at the Caret");
    assert!(h.part("header1.xml").contains("<instrText> PAGE </instrText>"));
    // It is for later sections, and tested with those.
    assert!(!h.app.shows("Link to Previous"));
    h.press("Different First Page");
    assert!(h.has("<titlePg/>"));
    h.press("Different First Page");
    assert!(h.has("!<titlePg/>"));
    h.press("Different Odd & Even Pages");
    assert!(h.has("settings.xml|<evenAndOddHeaders/>"));
    h.press("Different Odd & Even Pages");
    assert!(h.has("settings.xml|!<evenAndOddHeaders/>"));
    // The arrows beside a number go to the next round one.
    for (step, want) in [
        ("Header from Top up", "header=\"737\""),
        ("Header from Top down", "header=\"680\""),
        ("Footer from Bottom up", "footer=\"737\""),
        ("Footer from Bottom down", "footer=\"680\""),
    ] {
        h.press(step);
        assert!(h.has(want), "{step}: {}", h.part("document.xml"));
    }
    h.press("Header from Top = 1 in");
    assert!(h.has("header=\"1440\""));
    h.press("Footer from Bottom = 1 in");
    assert!(h.has("footer=\"1440\""));
    // Whether they lead to another page is tested with the pages.
    for name in ["Previous", "Next", "Close Header and Footer"] {
        h.done.entry(name.into()).or_default();
    }
    for step in [
        "Page Number > Top Left",
        "Page Number > Top Center",
        "Page Number > Top Right",
        "Page Number > Bottom Left",
        "Page Number > Bottom Right",
        "Page Number > Number of Pages at the Caret",
        "Page Number > Remove Page Numbers",
        "Page Number > Bottom Center",
        "Page Number > Format Page Numbers…",
    ] {
        h.press(step);
        if h.app.shows("Done") {
            h.app.keys("escape");
        }
    }
    h.nothing_is_left();
    h.press("Close Header and Footer");
    assert_eq!(h.app.session(|s| s.margin().map(|m| m.footer)), None);
    assert!(!h.app.shows("Header & Footer tab"));
}

/// While a picture is selected.
#[gpui::test]
fn picture(cx: &mut TestAppContext) {
    let mut app = written(cx);
    let png = app.folder.at("reef.png");
    image::RgbImage::from_pixel(160, 80, image::Rgb([40, 90, 160])).save(&png).unwrap();
    app.tap("Insert tab");
    app.tap("Picture…");
    app.cx.simulate_path_prompt_response(|_| Some(vec![png]));
    app.cx.run_until_parked();
    let mut h = Hands::new("Picture Format tab", app);
    let has = |h: &mut Hands, step: &'static str, want: &'static str| {
        h.press(step);
        assert!(h.has(want), "{step}: no {want} in {}", h.part("document.xml"));
    };
    // 72 points to the inch, and 12700 units to the point.
    // It is 4.23 cm wide and 2.12 cm high. The arrows go by 0.1 cm, which is 36000 units.
    has(&mut h, "Height up", "<wp:extent cx=\"1584000\" cy=\"792000\"/>");
    has(&mut h, "Height down", "<wp:extent cx=\"1512000\" cy=\"756000\"/>");
    has(&mut h, "Width up", "<wp:extent cx=\"1548000\" cy=\"774000\"/>");
    has(&mut h, "Width down", "<wp:extent cx=\"1512000\" cy=\"756000\"/>");
    has(&mut h, "Height = 1 in", "<wp:extent cx=\"1828800\" cy=\"914400\"/>");
    has(&mut h, "Width = 1 in", "<wp:extent cx=\"914400\" cy=\"457200\"/>");
    has(&mut h, "Reset Size", "<wp:extent cx=\"1524000\" cy=\"762000\"/>");
    let ways = [
        ("Wrap Text > Square", "<wp:wrapSquare wrapText=\"bothSides\"/>"),
        ("Wrap Text > Top and Bottom", "<wp:wrapTopAndBottom/>"),
        ("Wrap Text > Behind Text", "behindDoc=\"1\""),
        ("Wrap Text > In Front of Text", "behindDoc=\"0\""),
        ("Wrap Text > In Line with Text", "<wp:inline"),
    ];
    for (step, want) in ways {
        has(&mut h, step, want);
    }
    let places = [
        ("Position > Top Left", "left", "top"),
        ("Position > Top Center", "center", "top"),
        ("Position > Top Right", "right", "top"),
        ("Position > Middle Left", "left", "center"),
        ("Position > Middle Center", "center", "center"),
        ("Position > Middle Right", "right", "center"),
        ("Position > Bottom Left", "left", "bottom"),
        ("Position > Bottom Center", "center", "bottom"),
        ("Position > Bottom Right", "right", "bottom"),
    ];
    for (step, across, down) in places {
        h.press(step);
        let xml = h.part("document.xml");
        let aligned = |of: &str| {
            let from = xml.find(&format!("<wp:position{of} ")).unwrap();
            let rest = &xml[xml[from..].find("<wp:align>").unwrap() + from + 10..];
            rest[..rest.find('<').unwrap()].to_string()
        };
        assert_eq!((&*aligned("H"), &*aligned("V")), (across, down), "{step}");
    }
    has(&mut h, "Position > In Line with Text", "<wp:inline");
    h.press("Alt Text…");
    assert!(h.app.shows("Done"));
    h.app.keys("escape");
    h.press("Change Picture…");
    assert!(h.app.cx.did_prompt_for_paths());
    // Which of several is in front is tested with the pictures, as it takes two of them.
    for name in ["Bring Forward", "Send Backward", "Bring to Front", "Send to Back"] {
        h.done.entry(name.into()).or_default();
    }
    h.nothing_is_left();
}

/// A document that begins with a table of two rows and two columns.
fn with_table(cx: &mut TestAppContext) -> App {
    let mut app = start(None, cx);
    app.tap("Insert tab");
    app.tap("Table");
    app.tap("2 × 2 Table");
    for text in ["Site", "Count", "Reef", "12"] {
        app.typed(text);
        app.keys("tab");
    }
    // The last one made a row.
    app.keys("ctrl-z ctrl-home");
    app
}

const LOOKS: &[Case] = &[
    ("Header Row", "firstRow=\"0\""),
    ("Total Row", "lastRow=\"1\""),
    ("Banded Rows", "noHBand=\"1\""),
    ("First Column", "firstColumn=\"0\""),
    ("Last Column", "lastColumn=\"1\""),
    ("Banded Columns", "noVBand=\"0\""),
    ("Shading > Red; Shading > No Color", "!fill=\"FF0000\""),
];

/// The colours of every theme and document.
const STANDARD: &[(&str, &str)] = &[
    ("Dark Red", "C00000"),
    ("Red", "FF0000"),
    ("Orange", "FFC000"),
    ("Yellow", "FFFF00"),
    ("Light Green", "92D050"),
    ("Green", "00B050"),
    ("Light Blue", "00B0F0"),
    ("Blue", "0070C0"),
    ("Dark Blue", "002060"),
    ("Purple", "7030A0"),
];

/// A line at a side of a cell (“tc”) or a table (“tbl”) as it is in the file: its kind, its width in
/// eighths of a point and its colour.
fn line(xml: &str, of: &str, side: &str) -> Option<[String; 3]> {
    let lines = xml.split(&format!("<{of}Borders>")).nth(1)?.split(&format!("</{of}Borders>")).next()?;
    let tag = format!(" {}", lines.split(&format!("<{side} ")).nth(1)?.split('>').next()?);
    let value =
        |name: &str| tag.split(&format!(" {name}=\"")).nth(1).and_then(|v| v.split('"').next()).map(String::from);
    Some(["val", "sz", "color"].map(|name| value(name).unwrap_or_default()))
}

/// The sides of the table that have a line of their own for which this holds.
fn lined(xml: &str, is: impl Fn(&[String; 3]) -> bool) -> String {
    let sides = ["top", "bottom", "left", "right", "insideH", "insideV"].into_iter();
    sides.filter(|s| line(xml, "tbl", s).is_some_and(|l| is(&l))).collect::<Vec<_>>().join(" ")
}

const EDGES: &[(&str, &str)] = &[
    ("Bottom Border", "bottom"),
    ("Top Border", "top"),
    ("Left Border", "left"),
    ("Right Border", "right"),
    ("All Borders", "top bottom left right insideH insideV"),
    ("Outside Borders", "top bottom left right"),
    ("Inside Borders", "insideH insideV"),
    ("Inside Horizontal Border", "insideH"),
    ("Inside Vertical Border", "insideV"),
];

const PENS: &[(&str, [&str; 3])] = &[
    ("Line Style > Double", ["double", "4", "auto"]),
    ("Line Style > Dotted", ["dotted", "4", "auto"]),
    ("Line Style > Dashed", ["dashed", "4", "auto"]),
    ("Line Style > Dot-Dash", ["dotDash", "4", "auto"]),
    ("Line Style > Wave", ["wave", "4", "auto"]),
    ("Line Style > Single", ["single", "4", "auto"]),
    ("Line Width > ¼ pt", ["single", "2", "auto"]),
    ("Line Width > ½ pt", ["single", "4", "auto"]),
    ("Line Width > ¾ pt", ["single", "6", "auto"]),
    ("Line Width > 1 pt", ["single", "8", "auto"]),
    ("Line Width > 1½ pt", ["single", "12", "auto"]),
    ("Line Width > 2¼ pt", ["single", "18", "auto"]),
    ("Line Width > 3 pt", ["single", "24", "auto"]),
    ("Line Width > 4½ pt", ["single", "36", "auto"]),
    ("Line Width > 6 pt", ["single", "48", "auto"]),
];

#[gpui::test]
fn table_design(cx: &mut TestAppContext) {
    let mut h = Hands::new("Table Design tab", with_table(cx));
    h.ready = "ctrl-home";
    h.all(LOOKS.iter().copied());
    for (name, hex) in STANDARD.iter().chain(PALETTE) {
        h.press(leak(format!("Shading > {name}")));
        let xml = h.part("document.xml");
        let fill = xml.split(" fill=\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or_else(|| panic!("{name}"));
        assert!(alike(fill, hex), "{name}: {hex}, but {fill}");
        h.app.keys("ctrl-z");
    }
    // What is chosen for the line shows in the one that is put on a cell then.
    let put = |h: &mut Hands, pen: String| {
        h.press(leak(pen));
        h.press("Borders > Bottom Border");
        let xml = h.part("document.xml");
        h.app.keys("ctrl-z");
        line(xml.split("<tc>").nth(1).unwrap(), "tc", "bottom").unwrap()
    };
    for (pen, want) in PENS {
        assert_eq!(put(&mut h, pen.to_string()), want.map(String::from), "{pen}");
    }
    for (name, hex) in STANDARD.iter().chain(PALETTE) {
        let made = put(&mut h, format!("Line Color > {name}"));
        assert!(alike(&made[2], hex), "{name}: {hex}, but {}", made[2]);
    }
    for list in ["Shading", "Line Color"] {
        h.press(list);
        h.press("Color code = 1b2a52");
        h.done.get_mut(list).unwrap().insert("Color code".into());
    }
    assert!(h.has("fill=\"1B2A52\""));
    h.app.keys("ctrl-z");

    // All four cells are selected now, which is the whole table.
    h.app.keys("ctrl-home shift-down shift-end shift-right");
    for (name, want) in EDGES {
        h.press(leak(format!("Borders > {name}")));
        let xml = h.part("document.xml");
        assert_eq!(lined(&xml, |l| l[2] == "1B2A52"), *want, "{name}: {xml}");
        h.app.keys("ctrl-z");
    }
    h.press("Borders > Borders and Shading…");
    assert!(h.app.shows("Preview of the borders"));
    h.app.keys("escape");
    h.press("Borders > No Border");
    let xml = h.part("document.xml");
    assert_eq!(lined(&xml, |l| matches!(&*l[0], "nil" | "none")), EDGES[4].1, "{xml}");
    h.app.keys("ctrl-z");
    // Without a line to put there, the choices take lines away.
    h.press("Line Style > No Line");
    h.press("Borders > Bottom Border");
    let xml = h.part("document.xml");
    assert_eq!(lined(&xml, |l| matches!(&*l[0], "nil" | "none")), "bottom", "{xml}");
    h.app.keys("ctrl-z");
    h.press("Line Style > Single");
    h.app.keys("ctrl-home");
    assert_eq!(put(&mut h, "Line Color > Automatic".into()), ["single", "48", "auto"].map(String::from));

    let parts = h.app.session(|s| s.table_look().unwrap().parts);
    let styles = h.app.session(|s| s.table_styles(parts));
    assert!(styles.len() > 100);
    for style in styles.iter() {
        h.press(leak(format!("All Table Styles > {}", style.shown)));
        let used =
            h.part("document.xml").split("<tblStyle val=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
        let sheet = h.part("styles.xml");
        let own = sheet.split("<style ").find(|s| s.contains(&format!("styleId=\"{used}\"")));
        let named = own.is_some_and(|s| s.contains(&format!("<name val=\"{}\"/>", style.name)));
        assert!(named, "{} is not {used}", style.name);
        // Those next to it are in sight, and a press on one of them does the same.
        h.press(leak(style.shown.clone()));
    }
    h.nothing_is_left();
}

/// Both cells of the first row, before each case.
const ROW: &str = "ctrl-home shift-end shift-right";

const CELLS: &[Case] = &[
    ("Repeat Header Rows", "<tblHeader/>"),
    ("Repeat Header Rows; Repeat Header Rows", "!<tblHeader/>"),
    ("Sort…", "?Preview of the order"),
    ("Center Table", "<jc val=\"center\"/>"),
    ("Align Table Right", "<jc val=\"right\"/>"),
    ("Align Table Right; Align Table Left", "!<jc val=\"right\"/>"),
    ("Merge Cells", "<gridSpan val=\"2\"/>"),
    ("Split Cells…", "?Done"),
    ("keys down; Split Table", "</tbl><p/><tbl>"),
    ("AutoFit > AutoFit Contents", "<tcW w=\"0\" type=\"auto\"/>"),
    ("AutoFit > AutoFit Window", "<tblW w=\"5000\" type=\"pct\"/>"),
    ("AutoFit > Fixed Column Width", "<tblLayout type=\"fixed\"/>"),
    // Lengths go by 0.1 cm. The row is 0.49 cm high, a line of 11 points of Carlito and
    // the line around it, and the columns are 7.96 cm wide.
    ("Row Height = 1 in", "<trHeight val=\"1440\" hRule=\"atLeast\"/>"),
    ("Row Height up", "<trHeight val=\"283\" hRule=\"atLeast\"/>"),
    ("Row Height = 1 in; Row Height down", "<trHeight val=\"1417\" hRule=\"atLeast\"/>"),
    ("Column Width = 1 in", "<gridCol w=\"1440\"/>"),
    ("Column Width up", "<gridCol w=\"4535\"/>"),
    ("Column Width down", "<gridCol w=\"4479\"/>"),
    ("Row Height = 1 in; Distribute Rows", "!val=\"1440\""),
    ("keys left; Column Width = 1 in; Distribute Columns", "<gridCol w=\"2976\"/><gridCol w=\"2976\"/>"),
    ("Align Top Center", "<jc val=\"center\"/>"),
    ("Align Top Right", "<jc val=\"right\"/>"),
    ("Align Center Left", "<vAlign val=\"center\"/></tcPr><p>"),
    ("Align Center", "<vAlign val=\"center\"/></tcPr><p><pPr><jc val=\"center\"/>"),
    ("Align Center Right", "<vAlign val=\"center\"/></tcPr><p><pPr><jc val=\"right\"/>"),
    ("Align Bottom Left", "<vAlign val=\"bottom\"/></tcPr><p>"),
    ("Align Bottom Center", "<vAlign val=\"bottom\"/></tcPr><p><pPr><jc val=\"center\"/>"),
    ("Align Bottom Right", "<vAlign val=\"bottom\"/></tcPr><p><pPr><jc val=\"right\"/>"),
    ("Align Bottom Right; Align Top Left", "!<vAlign val=\"bottom\"/>"),
];

#[gpui::test]
fn table_layout(cx: &mut TestAppContext) {
    let app = with_table(cx);
    // Letters are wider in tests than in the window, and here every button has to be in sight.
    app.cx.simulate_resize(size(px(1800.0), px(900.0)));
    app.cx.run_until_parked();
    let mut h = Hands::new("Table Layout tab", app);
    h.ready = ROW;
    h.all(CELLS.iter().copied());
    // What is selected, by the text of its cells, and what there is after a press.
    let chosen = |h: &mut Hands| {
        let cells = h.app.session(|s| s.cells().unwrap());
        format!("{:?} {:?}", cells.rows, cells.columns)
    };
    for (unit, want) in [("Cell", "0..1 0..1"), ("Column", "0..2 0..1"), ("Row", "0..1 0..2"), ("Table", "0..2 0..2")] {
        h.app.keys("ctrl-home");
        h.press(leak(format!("Select > Select {unit}")));
        assert_eq!(chosen(&mut h), want, "{unit}");
    }
    let start = h.part("document.xml");
    let steps = [
        ("Insert Above", "|/Site|Count/Reef|12"),
        ("Insert Below", "Site|Count/|/Reef|12"),
        ("Insert Left", "|Site|Count/|Reef|12"),
        ("Insert Right", "Site||Count/Reef||12"),
        ("Delete > Delete Rows", "Reef|12"),
        ("Delete > Delete Columns", "Count/12"),
        ("Delete > Delete Table", ""),
    ];
    for (step, want) in steps {
        h.app.keys("ctrl-home");
        h.press(step);
        let xml = h.part("document.xml");
        let text = |cell: &str| cell.split("<t>").skip(1).filter_map(|t| t.split('<').next()).collect::<String>();
        let row = |row: &str| row.split("<tc>").skip(1).map(text).collect::<Vec<_>>().join("|");
        let table = xml.split("<tr>").skip(1).map(row).collect::<Vec<_>>().join("/");
        assert_eq!(table, want, "{step}");
        h.app.keys("ctrl-z");
        assert_eq!(h.part("document.xml"), start, "{step}");
        h.app.keys("ctrl-home");
        h.app.tap(h.tab);
    }
    h.nothing_is_left();
}
