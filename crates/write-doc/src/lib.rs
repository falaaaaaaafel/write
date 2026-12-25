//! The document behind Write: its content, every edit to it, and lossless `.docx` files.
mod change;
mod clip;
mod document;
mod edit;
pub mod field;
pub mod format;
pub mod levels;
mod lines;
pub mod lists;
pub mod model;
mod moving;
pub mod numbering;
mod numbers;
mod order;
pub mod package;
pub mod page;
pub mod picture;
mod section;
mod store;
mod styles;
pub mod table;
mod template;
pub mod theme;
pub mod time;
pub mod xml;

pub use change::{Capitals, CharChange, Like, ParaChange, SIZE_RANGE, SIZES};
pub use clip::Clip;
pub use document::{Document, Draft, Sheet, Snapshot};
pub use edit::{Editor, Pos, Selection, mark_props, props_of, typing_props};
pub use lines::{Edge, Line};
pub use moving::between_fields;
pub use page::{Chapter, Columns, PageChange, Start, Which};
pub use picture::{DrawingChange, PictureFile, Wrapping};
pub use section::Keep;
pub use store::read_aside;
pub use styles::{StyleDraft, leads_to};
pub use template::Paper;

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
