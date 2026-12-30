//! The document behind Write: its content, every edit to it, and lossless `.docx` files.
pub mod authorities;
mod boxes;
mod caption;
mod change;
mod cites;
mod citing;
mod clip;
pub mod code;
mod contents;
mod direction;
mod document;
mod edit;
pub mod field;
pub mod format;
mod fresh;
mod home;
pub mod index;
mod indexing;
pub mod levels;
mod lines;
mod link;
mod listing;
pub mod lists;
mod marking;
mod marks;
pub mod model;
mod moving;
mod notes;
mod noting;
pub mod numbering;
mod numbers;
mod order;
pub mod package;
pub mod page;
pub mod picture;
mod placing;
mod proofing;
pub mod refs;
pub mod rich;
mod rows;
mod section;
mod sources;
mod store;
mod styles;
pub mod table;
mod template;
pub mod theme;
pub mod time;
pub mod toc;
pub mod xml;
mod xref;
mod zotero;

pub use caption::{Caption, CaptionKind, CaptionNumbers};
pub use change::{Capitals, CharChange, Like, ParaChange, SIZE_RANGE, SIZES};
pub use cites::{CiteStyle, InText};
pub use citing::{Listed, StyleSample};
pub use clip::Clip;
pub use contents::Stays;
pub use direction::{RtlScript, Setting, depths, from_right, is_vowel_sign};
pub use document::{Document, Draft, Sheet, Snapshot};
pub use edit::{Editor, Pos, Selection, mark_props, props_of, typing_props};
pub use fresh::Moved;
pub use lines::{Edge, Line};
pub use link::{LinkGoal, LinkHere, TOP};
pub use listing::{Authorities, Contents, Index};
pub use marking::Entry;
pub use marks::is_bookmark_name;
pub use moving::{between_fields, stands_alone};
pub use notes::{LONGEST_MARK, NoteKind, NoteMark, NoteOptions, NotePlace, NoteRef, Notes, Restart, above_notes};
pub use noting::NoteLine;
pub use page::{Binding, Chapter, Columns, PageChange, Start, Which};
pub use picture::{DrawingChange, PictureFile, Wrapping};
pub use proofing::{Filled, Proofing};
pub use refs::Way;
pub use section::Keep;
pub use sources::Source;
pub use store::read_aside;
pub use styles::{StyleDraft, leads_to};
pub use template::{Paper, language_for};
pub use xref::{Reference, Show, Target, TargetKind};
pub use zotero::{Answers, Errand, Talk, Turn};

/// Why a document could not be read, written or edited.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("It is not a Word document.")]
    NotDocx,
    #[error("It is of the kind that Word made before 2007. Save it as .docx in Word or LibreOffice first.")]
    OldDoc,
    #[error("It is protected by a password. Remove the password in Word or LibreOffice first.")]
    Protected,
    #[error("It unpacks to more than Write can open safely.")]
    TooLarge,
    #[error("It is damaged ({0}). If there is another copy of it, open that one.")]
    Xml(String),
    #[error("It is damaged or incomplete ({0}). If you downloaded or copied it, do that again.")]
    Zip(String),
    #[error("The document could not be changed: {0}")]
    Edit(String),
}

pub type Result<T> = std::result::Result<T, Error>;
