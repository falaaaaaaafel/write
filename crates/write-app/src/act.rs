//! What the user can ask for, however they ask: with a button, a key or the mouse.
use crate::spread::Zoom;
use gpui::{Action, App, KeyBinding, SharedString};
use std::path::{Path, PathBuf};
use write_cite::Cite;
use write_doc::{
    CharChange, Edge, Entry, Errand, Keep, Line, NoteKind, PageChange, ParaChange, Pos, Start, Wrapping,
    format::{Align, LineHeight, LineStyle, VAlign},
    lists::ListKind,
    table::TableChange,
    theme::Paint,
};
use write_session::{
    Appearance, Beside, Case, DOCUMENTS, Layer, Motion, PdfWishes, Scope, Toggle, Unit, with_extension,
};

/// What happens once a document is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Stay,
    Close,
}

/// What a file will hold that the user gives a name to.
#[derive(Clone, Debug, PartialEq)]
pub enum Named {
    Document(After),
    Pdf(PdfWishes),
}

impl Named {
    /// The file with the ending that is right for it.
    pub fn file(&self, chosen: &Path) -> PathBuf {
        with_extension(chosen.into(), if matches!(self, Named::Pdf(_)) { &["pdf"] } else { DOCUMENTS })
    }

    /// What to call it, by the name of the file that the document has or would have.
    pub fn name(&self, document: &str) -> String {
        match self {
            Named::Document(_) => document.into(),
            Named::Pdf(_) => Path::new(document).with_extension("pdf").to_string_lossy().into_owned(),
        }
    }

    /// Puts it there, whatever is there now.
    pub fn put(&self, to: PathBuf) -> Act {
        match self {
            Named::Document(after) => Act::SaveOver(Some(to), *after),
            Named::Pdf(wishes) => Act::ExportTo(to, wishes.clone()),
        }
    }

    /// Asks for another name.
    pub fn again(&self) -> (&'static str, Act) {
        match self {
            Named::Document(after) => ("Save As…", Act::SaveAs(*after)),
            Named::Pdf(wishes) => ("Other Name…", Act::ExportAs(wishes.clone())),
        }
    }
}

/// What can be done with a chapter in the pane: a heading with all that is below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// Shows its heading and puts the caret there.
    Go,
    Select,
    Delete,
    /// One level down, or else up.
    Level(bool),
    /// Past the chapter after it, or else past the one before it.
    Pass(bool),
    /// Before another heading, or to the end.
    Move(Option<usize>),
    /// A new heading beside it.
    Add(Beside),
}

/// The lists that buttons of the ribbon open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Drop {
    Case,
    Underline,
    Highlight,
    Color,
    Bullets,
    Numbers,
    Levels,
    Spacing,
    /// The colour and the lines around what is selected, whatever that is.
    ParaShading,
    ParaBorders,
    Styles,
    PageNumber,
    Margins,
    Orientation,
    Size,
    Columns,
    Breaks,
    Position,
    Wrap,
    Table,
    SelectCells,
    DeleteCells,
    AutoFit,
    TableStyles,
    /// The same for the cells of a table.
    Shading,
    PenStyle,
    PenWidth,
    PenColor,
    Borders,
    Appearance,
    Contents,
    ContentsLevel,
    NextNote,
    ConvertNotes,
    Bibliography,
    Zotero,
    Marks,
}

/// Where mistakes get a mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marks {
    AsYouType,
    NotHere,
    Never,
}

/// What is done about a mistake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mend {
    /// Puts this in its place, or wherever the word is wrong.
    With(SharedString),
    Everywhere(SharedString),
    /// Takes out a word that is there twice.
    Remove,
    IgnoreOnce,
    IgnoreAll,
    /// Adds the word to the dictionary of the user.
    Learn,
}

impl Drop {
    /// What the list is called, and the button that opens it.
    pub const fn name(self) -> &'static str {
        match self {
            Drop::Case => "Change Case",
            Drop::Underline => "Kinds of Underline",
            Drop::Highlight => "Highlight Colors",
            Drop::Color => "Font Colors",
            Drop::Bullets => "Kinds of Bullets",
            Drop::Numbers => "Kinds of Numbers",
            Drop::Levels => "Kinds of Multilevel Lists",
            Drop::Spacing => "Line and Paragraph Spacing",
            Drop::ParaShading => "Shading Colors",
            Drop::ParaBorders => "Kinds of Borders",
            Drop::Styles => "All Styles",
            Drop::PageNumber => "Page Number",
            Drop::Margins => "Margins",
            Drop::Orientation => "Orientation",
            Drop::Size => "Size",
            Drop::Columns => "Columns",
            Drop::Breaks => "Breaks",
            Drop::Position => "Position",
            Drop::Wrap => "Wrap Text",
            Drop::Table => "Table",
            Drop::SelectCells => "Select",
            Drop::DeleteCells => "Delete",
            Drop::AutoFit => "AutoFit",
            Drop::TableStyles => "All Table Styles",
            Drop::Shading => "Shading",
            Drop::PenStyle => "Line Style",
            Drop::PenWidth => "Line Width",
            Drop::PenColor => "Line Color",
            Drop::Borders => "Borders",
            Drop::Appearance => "Appearance",
            Drop::Contents => "Table of Contents",
            Drop::ContentsLevel => "Add Text",
            Drop::NextNote => "Next Footnote",
            Drop::ConvertNotes => "Convert Notes",
            Drop::Bibliography => "Bibliography",
            Drop::Zotero => "Zotero",
            Drop::Marks => "Mark Mistakes",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    New,
    Open,
    OpenFile(PathBuf),
    Save(After),
    SaveAs(After),
    /// Saves in this file or the document's own, whatever is there now.
    SaveOver(Option<PathBuf>, After),
    /// Dialog for making a PDF file.
    Export,
    /// Asks for a name for a PDF file.
    ExportAs(PdfWishes),
    /// Makes a PDF file, whatever is there now.
    ExportTo(PathBuf, PdfWishes),
    /// Opens a file in the program that the system has for it.
    Show(PathBuf),
    Close,
    /// Closes and lets go of what is not saved.
    Abandon,
    /// Opens the copy that was left behind when Write stopped, or throws it away.
    Recover,
    /// Asks whether the copy that was left behind may go, or throws it away.
    Discard,
    DiscardNow,

    ZoomIn,
    ZoomOut,
    Zoom(Zoom),
    ToggleNav,
    /// Shows the headings in the pane, or else the pages.
    Headings(bool),
    /// So many levels of them, with all that is deeper folded away.
    ShowLevels(usize),
    /// What can be done with one of them.
    HeadingMenu(usize),
    Heading(usize, Work),
    /// Shows what the pages are made of, or no longer.
    Structure,
    /// Shows spaces, breaks and hidden text, or no longer.
    Signs,
    /// A dark window or a bright one.
    Appearance(Appearance),
    /// How large the words and buttons are, in percent. Without a number, as the desktop has them.
    Resize(Option<u16>),
    /// Dark pages in a dark window, or no longer.
    DarkPage,
    /// Shows the rulers, or no longer.
    Rulers,
    /// What a click on the ruler makes from now on.
    NextTabKind,
    NextPage,
    PreviousPage,

    /// Moves the caret. With the flag, what it passes is selected.
    Go(Motion, bool),
    /// Moves the caret by a screen, down or up.
    Screen(bool, bool),
    SelectAll,
    Type(&'static str),
    Enter,
    LineBreak,
    /// A tab, or back to the cell before.
    Tab(bool),
    Erase(Motion),
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    PasteText,

    /// Takes the look of the selected text along to what is selected next. With the flag that goes on
    /// until it is told to stop.
    PaintLook(bool),
    /// Keeps the look of the selected text, and gives it to other text.
    CopyLook,
    PasteLook,

    Turn(Toggle),
    Letters(CharChange),
    Case(Case),
    /// Goes from small letters to capitals and back.
    NextCase,
    /// Puts lines around what is selected, or takes them away.
    Lines(Edge, Option<Line>),
    /// Puts a colour behind it.
    Ground(Option<Paint>),
    /// A line from one side of the text to the other.
    Rule,
    /// Aligns paragraphs, or back to the side where lines begin when they are so already.
    Align(Align),
    /// Lets paragraphs run from right to left, or back when they do so already.
    FromRight(bool),
    /// Moves the selected headings and items of lists one level down, or else up. Other text becomes a heading.
    LevelParas(bool),
    /// Moves the selected paragraphs past the one after them, or else past the one before.
    MoveParas(bool),
    Paras(Vec<ParaChange>),
    /// Puts some space before the paragraphs, or takes it away.
    SpaceBefore,
    /// Takes away all formatting that was set by hand.
    ClearAll,
    /// Makes a list of this kind, or ends it when it is one already.
    List(ListKind),
    /// Makes a list of this kind, or ends any list.
    SetList(Option<ListKind>),
    /// Numbers the headings by one of the schemes that are offered, or not at all.
    Chapters(Option<usize>),
    /// Asks how each level of the chapter numbers is.
    ChapterLevels,
    /// The same for the list around the caret, or a new one.
    ListLevels,
    /// Gives a style by its name.
    Style(SharedString),

    /// What can be done with a style, by its name.
    StyleMenu(SharedString),
    /// Lets a style look like the selected text.
    MatchStyle(SharedString),
    /// Dialogs: for a style by its name, for a new one, for letters, for paragraphs, for the lines around
    /// them, for their order and for the number of a list.
    ModifyStyle(SharedString),
    NewStyle,
    Font,
    Paragraph,
    /// The same at the page with the tab stops.
    TabStops,
    Frame,
    Sort,
    NumberValue,
    /// Lets the numbers of a list begin again, or go on from the list before.
    RestartNumbers,
    ContinueNumbers,

    /// Goes on on a new page, or puts an empty one where the caret is.
    PageBreak,
    BlankPage,
    /// Goes on in the next column, or begins a new section.
    ColumnBreak,
    SectionBreak(Start),
    /// Changes the pages of a part of the document.
    Pages(Scope, Vec<PageChange>),
    /// Makes one section of this one and the next. When their pages differ, the user says which to keep.
    JoinSections(usize),
    JoinKeeping(usize, Keep),
    /// What can be done with these sections, which share a card in the pane with the pages.
    SectionMenu(usize, usize),
    /// Lets a header be that of the section before, or gives the section one of its own.
    LinkMargin(bool),
    /// Links it although that takes its text away.
    DropMargin,
    /// To write in the header of the page, or in its footer.
    Margin(bool),
    /// To the next page that shows another header, or to one before.
    MarginBeside(bool),
    LeaveMargin,
    /// Puts page numbers at the top or bottom of the pages, or where the caret is. With the flag that is
    /// how many pages there are.
    Numbers(bool, Align),
    NumberHere(bool),
    RemoveNumbers,
    /// Dialogs: for the pages, opened at one of its tabs, and for how pages are numbered.
    PageSetup(usize),
    PageNumbers,
    /// Dialogs for columns and for the lines around pages.
    MoreColumns,
    PageBorders,

    /// Lets the user choose files for new pictures, or one instead of the selected picture.
    InsertPicture,
    ChangePicture,
    /// Gives the selected picture the size it came with.
    ResetPicture,
    /// The dialog for what the picture shows.
    AltText,
    /// How the text goes around the selected picture, and one of nine places on the page for it.
    Wrap(Wrapping),
    Spot(Align, VAlign),
    Layer(Layer),
    /// The width or the height of the selected picture.
    PictureWidth(f32),
    PictureHeight(f32),

    /// Puts in a table with so many columns and rows, or asks for how many.
    InsertTable(usize, usize),
    TableSize,
    /// Changes the selected cells, or their rows, columns or table.
    Table(TableChange),
    /// The dialog for how many cells to make of the selected ones.
    SplitCells,
    SelectCells(Unit),
    /// Puts the text of the selected cells in one of nine places in them.
    AlignCells(Align, VAlign),
    /// What the lines are to look like that are put on cells from now on. Without a style they are
    /// taken away.
    PenStyle(Option<LineStyle>),
    PenWidth(f32),
    PenColor(Option<Paint>),

    /// Puts in a table of contents with the headings down to this level, with a title or without.
    Contents(usize, bool),
    /// Dialogs: for a table of contents made to measure, for a list of figures or the like, and for the table at the
    /// caret.
    MoreContents,
    Figures,
    ChangeContents,
    /// Writes the table or index at the caret anew, so that it looks as its styles say again, or takes it away.
    UpdateList,
    RemoveList,
    /// Makes headings of the selected paragraphs, so that tables of contents have them, or plain text.
    ContentsLevel(Option<usize>),
    /// Works out anew all that Write works out from the text, such as numbers and references.
    UpdateFields,
    /// Brings the whole document up to date, as it asks for.
    UpdateAll,
    /// Makes a note at the caret, or asks for one with a mark of the writer's own.
    Note(NoteKind),
    OwnMark,
    /// Goes to the next note of a kind, or to the one before.
    NextNote(NoteKind, bool),
    /// Goes from the text to the note at the caret or after it, or from a note back to the text.
    CrossNote,
    /// Makes notes of the other kind: all of this kind, or all that there are. Or only the one at the caret.
    ConvertNotes(Option<NoteKind>),
    ConvertNote,
    DeleteNote,
    /// The dialog for how notes look and are numbered.
    NoteOptions,
    /// Dialogs for citations. What a citation that is being made has so far goes along with those for the sources, so
    /// that one can go back to it.
    Cite(Option<Vec<Cite>>),
    /// The sources of the document, with one of them chosen.
    Sources(Option<String>, Option<Vec<Cite>>),
    /// What is known about one of them, or about a new one.
    EditSource(Option<String>, Option<Vec<Cite>>),
    CiteStyle,
    /// Takes the citation at the caret out of the text.
    DeleteCitation,
    /// Puts in a list of all that is cited, with a title or without.
    SourceList(Option<&'static str>),
    /// Writes all citations and the lists of sources anew.
    UpdateCitations,
    /// Lets a running Zotero do something, answers what it asks, or stops to wait for it.
    Zotero(Errand),
    TellZotero(i64),
    LeaveZotero,
    /// Dialogs for an entry of the index and for a reference to a court or a law. With a place, they are about the
    /// mark that is there.
    MarkEntry(Option<Pos>),
    MarkCitation(Option<Pos>),
    /// Puts such a mark at what is selected, or wherever these words are.
    Mark(Entry, Option<String>),
    DeleteMark(Pos),
    /// Marks what a list of words in another file says.
    MarkFromFile,
    /// Dialogs for an index and for tables of authorities, or for those at the caret.
    Index,
    Authorities,
    /// Dialogs: for a caption, for a reference to another place, for bookmarks and for a link.
    Caption,
    CrossReference,
    Bookmark,
    Link,
    /// Goes to where the link at the caret leads, or makes plain text of it.
    OpenLink,
    RemoveLink,

    Find,
    Replace,
    /// Goes to the next place that has what was looked for, or to the one before.
    FindNext(bool),
    ReplaceNext,
    ReplaceAll,
    CloseFind,

    /// The dialog for verses of the Qur'an, and the panel with the letters for Arabic words in another script.
    Verse,
    Transliteration,
    CloseTransliteration,

    /// The panel that leads through the mistakes.
    Spelling,
    CloseSpelling,
    /// Goes to the next mistake and shows what can be done about it.
    NextMistake,
    /// Does something about the mistake at the caret.
    Mend(Mend),
    MarkMistakes(Marks),
    /// Dialogs for the language that text is in and for the words that the user added.
    Language,
    Dictionary,

    /// The menu at the caret.
    Menu,
    /// Opens a list of the ribbon, or closes it.
    Drop(Drop),
    /// Leads through the controls of the window.
    FocusNext,
    FocusPrevious,
    /// To the next control of the ribbon or the one before, and not out of it.
    Along(bool),
    /// To the row below in a menu, or above.
    FocusRow(bool),
    /// Shows the letters that press the controls of the ribbon. With the flag it is Alt that asks,
    /// which counts only when nothing else was done while it was held down.
    KeyTips(bool),
    /// To the tab after the one that is open, or before it, and up to it from the ribbon.
    TabBeside(bool),
    ToTab,
    /// From the text to the ribbon, to the list of pages, and back to the text.
    FocusPart,
    /// Leaves a menu, a question or the ribbon.
    Escape,
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = write, no_json)]
pub struct Do(pub Act);

/// The same from the keyboard while a box for text has the focus. Only the box hears of it, while what
/// is pressed with the mouse is always about the document.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = write, no_json)]
pub struct Put(pub Act);

/// Where a key works: everywhere, or only while a part of the window has the focus.
type Place = Option<&'static str>;
const DESK: Place = Some("Desk");
const LIST: Place = Some("List");
const TABS: Place = Some("Tabs");
const RIBBON: Place = Some("Ribbon");
/// Wherever text is written, on a page or in a box.
const TEXT: Place = Some("Desk and Field");

/// A step up or down in size, and the like.
fn letters(c: CharChange) -> Act {
    Act::Letters(c)
}

fn line(n: f32) -> Act {
    Act::Paras(vec![ParaChange::Line(LineHeight::Multiple(n))])
}

/// Keys as in Word. The first key of an act is the one shown next to it.
fn keys() -> Vec<(&'static str, Act, Place)> {
    use Act::*;
    use Motion::*;
    let mut out = vec![
        ("ctrl-n", New, None),
        ("ctrl-o", Open, None),
        ("ctrl-s", Save(After::Stay), None),
        ("shift-f12", Save(After::Stay), None),
        ("f12", SaveAs(After::Stay), None),
        ("ctrl-w", Close, None),
        ("ctrl-f4", Close, None),
        ("ctrl-pagedown", NextPage, None),
        ("ctrl-pageup", PreviousPage, None),
        ("ctrl-a", SelectAll, None),
        ("ctrl-z", Undo, None),
        ("alt-backspace", Undo, None),
        ("ctrl-y", Redo, None),
        ("ctrl-x", Cut, None),
        ("shift-delete", Cut, None),
        ("ctrl-c", Copy, None),
        ("ctrl-insert", Copy, None),
        ("ctrl-v", Paste, None),
        ("shift-insert", Paste, None),
        ("ctrl-shift-v", PasteText, None),
        ("tab", FocusNext, None),
        ("shift-tab", FocusPrevious, None),
        ("f6", FocusPart, None),
        ("alt", KeyTips(true), None),
        ("f10", KeyTips(false), None),
        ("escape", Escape, None),
        ("down", FocusRow(true), LIST),
        ("up", FocusRow(false), LIST),
        ("right", FocusNext, LIST),
        ("left", FocusPrevious, LIST),
        ("right", TabBeside(true), TABS),
        ("left", TabBeside(false), TABS),
        ("down", FocusNext, TABS),
        ("right", Along(true), RIBBON),
        ("left", Along(false), RIBBON),
        ("up", ToTab, RIBBON),
        ("shift-f10", Menu, DESK),
        ("menu", Menu, DESK),
        ("enter", Enter, TEXT),
        ("shift-enter", LineBreak, TEXT),
        ("ctrl-enter", PageBreak, DESK),
        ("ctrl-shift-enter", ColumnBreak, DESK),
        ("alt-shift-p", NumberHere(false), DESK),
        ("tab", Tab(false), DESK),
        ("shift-tab", Tab(true), DESK),
        ("ctrl-tab", Type("\t"), DESK),
        ("ctrl-shift-space", Type("\u{a0}"), DESK),
        ("backspace", Erase(Left), TEXT),
        ("shift-backspace", Erase(Left), TEXT),
        ("delete", Erase(Right), TEXT),
        ("ctrl-backspace", Erase(WordLeft), TEXT),
        ("ctrl-delete", Erase(WordRight), TEXT),
        ("pagedown", Screen(true, false), DESK),
        ("pageup", Screen(false, false), DESK),
        ("shift-pagedown", Screen(true, true), DESK),
        ("shift-pageup", Screen(false, true), DESK),
        ("ctrl-f", Find, None),
        ("ctrl-h", Replace, None),
        ("shift-f4", FindNext(false), None),
        ("f3", FindNext(false), None),
        ("ctrl-alt-c", CopyLook, None),
        ("ctrl-alt-f", Note(NoteKind::Foot), None),
        ("ctrl-alt-d", Note(NoteKind::End), None),
        ("ctrl-shift-c", CopyLook, None),
        ("ctrl-alt-v", PasteLook, None),
        ("shift-f3", NextCase, None),
        ("ctrl-b", Turn(Toggle::Bold), None),
        ("ctrl-i", Turn(Toggle::Italic), None),
        ("ctrl-u", Turn(Toggle::Underline), None),
        ("ctrl-=", Turn(Toggle::Sub), None),
        ("ctrl-shift-=", Turn(Toggle::Super), None),
        ("ctrl-+", Turn(Toggle::Super), None),
        ("ctrl-shift-w", letters(CharChange::Underline(Some("words"))), None),
        ("ctrl-shift-d", letters(CharChange::Underline(Some("double"))), None),
        ("ctrl-shift-k", Turn(Toggle::SmallCaps), None),
        ("ctrl-shift-a", Turn(Toggle::AllCaps), None),
        ("ctrl-shift-h", Turn(Toggle::Hidden), None),
        ("ctrl-d", Font, None),
        ("ctrl-space", letters(CharChange::Clear), None),
        ("ctrl-shift-.", letters(CharChange::Grow(true)), None),
        ("ctrl->", letters(CharChange::Grow(true)), None),
        ("ctrl-shift-,", letters(CharChange::Grow(false)), None),
        ("ctrl-<", letters(CharChange::Grow(false)), None),
        ("ctrl-]", letters(CharChange::Nudge(true)), None),
        ("ctrl-[", letters(CharChange::Nudge(false)), None),
        ("ctrl-l", Align(self::Align::Left), None),
        ("ctrl-e", Align(self::Align::Center), None),
        ("ctrl-r", Align(self::Align::Right), None),
        ("ctrl-j", Align(self::Align::Justify), None),
        // Word has Ctrl with one of the two Shift keys, which look the same to a window here.
        ("ctrl-shift-r", FromRight(true), None),
        ("ctrl-m", Paras(vec![ParaChange::Deeper(true)]), None),
        ("ctrl-shift-m", Paras(vec![ParaChange::Deeper(false)]), None),
        ("alt-shift-left", LevelParas(false), None),
        ("alt-shift-right", LevelParas(true), None),
        ("alt-shift-up", MoveParas(false), None),
        ("alt-shift-down", MoveParas(true), None),
        ("ctrl-t", Paras(vec![ParaChange::Hang(true)]), None),
        ("ctrl-shift-t", Paras(vec![ParaChange::Hang(false)]), None),
        ("ctrl-1", line(1.0), None),
        ("ctrl-5", line(1.5), None),
        ("ctrl-2", line(2.0), None),
        ("ctrl-0", SpaceBefore, None),
        ("ctrl-q", Paras(vec![ParaChange::Clear]), None),
        ("ctrl-shift-8", Signs, None),
        ("ctrl-*", Signs, None),
        ("ctrl-shift-l", List(ListKind::bullet(0)), None),
        ("ctrl-shift-n", Style("Normal".into()), None),
        ("ctrl-alt-1", Style("Heading 1".into()), None),
        ("ctrl-alt-2", Style("Heading 2".into()), None),
        ("ctrl-alt-3", Style("Heading 3".into()), None),
        ("ctrl-k", Link, None),
        ("ctrl-shift-f5", Bookmark, None),
        ("alt-shift-x", MarkEntry(None), None),
        ("alt-shift-i", MarkCitation(None), None),
        ("f9", UpdateFields, None),
        ("f7", Spelling, None),
        ("alt-f7", NextMistake, None),
    ];
    let moves = [
        ("left", "shift-left", Left),
        ("right", "shift-right", Right),
        ("up", "shift-up", Up),
        ("down", "shift-down", Down),
        ("home", "shift-home", LineStart),
        ("end", "shift-end", LineEnd),
        ("ctrl-left", "ctrl-shift-left", WordLeft),
        ("ctrl-right", "ctrl-shift-right", WordRight),
        ("ctrl-up", "ctrl-shift-up", ParaUp),
        ("ctrl-down", "ctrl-shift-down", ParaDown),
        ("ctrl-home", "ctrl-shift-home", Start),
        ("ctrl-end", "ctrl-shift-end", End),
    ];
    out.extend(moves.iter().flat_map(|(k, s, m)| [(*k, Go(*m, false), TEXT), (*s, Go(*m, true), TEXT)]));
    out
}

pub fn bind_keys(cx: &mut App) {
    use Act::*;
    for (key, act, place) in keys() {
        let general = matches!(act, SelectAll | Undo | Redo | Cut | Copy | Paste | PasteText);
        cx.bind_keys([KeyBinding::new(key, Do(act.clone()), if place == TEXT { DESK } else { place })]);
        // Of keys that work in the same place, the last one counts.
        if place == TEXT || general {
            cx.bind_keys([KeyBinding::new(key, Put(act), Some("Field"))]);
        }
    }
}

/// How to press the keys of an act, for example “Ctrl+N”.
pub fn key_name(act: &Act) -> Option<SharedString> {
    let (key, ..) = keys().into_iter().find(|(_, a, _)| a == act)?;
    let name = |p: &str| match p {
        "pagedown" => "Page Down".into(),
        "pageup" => "Page Up".into(),
        "." => ">".into(),
        "," => "<".into(),
        p => p[..1].to_uppercase() + &p[1..],
    };
    Some(key.split('-').map(name).collect::<Vec<_>>().join("+").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_in_words() {
        assert_eq!(key_name(&Act::New).unwrap(), "Ctrl+N");
        assert_eq!(key_name(&Act::SaveAs(After::Stay)).unwrap(), "F12");
        assert_eq!(key_name(&Act::PasteText).unwrap(), "Ctrl+Shift+V");
        assert_eq!(key_name(&Act::NextPage).unwrap(), "Ctrl+Page Down");
        assert_eq!(key_name(&Act::Turn(Toggle::Super)).unwrap(), "Ctrl+Shift+=");
        assert_eq!(key_name(&letters(CharChange::Grow(true))).unwrap(), "Ctrl+Shift+>");
        assert_eq!(key_name(&Act::ToggleNav), None);
    }

    #[test]
    fn no_key_does_two_things() {
        let mut k: Vec<_> = keys().into_iter().map(|k| (k.0, k.2)).collect();
        k.sort_unstable();
        assert!(k.windows(2).all(|w| w[0] != w[1]));
    }

    /// Word uses these for something else, so they must not zoom here.
    #[test]
    fn keys_that_wait_for_their_use_in_word() {
        for key in ["ctrl--", "ctrl-shift-s"] {
            assert!(keys().iter().all(|k| k.0 != key), "{key}");
        }
    }
}
