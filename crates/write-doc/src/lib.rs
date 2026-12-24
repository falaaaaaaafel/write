//! The document behind Write: its content, every edit to it, and lossless `.docx` files.
mod change;
mod clip;
mod document;
mod edit;
pub mod format;
pub mod lists;
pub mod model;
pub mod numbering;
mod order;
pub mod package;
pub mod page;
pub mod picture;
mod store;
mod styles;
mod template;
pub mod theme;
pub mod xml;

pub use change::{CharChange, ParaChange, SIZE_RANGE, SIZES};
pub use clip::Clip;
pub use document::{Document, Draft, Sheet, Snapshot};
pub use edit::{Editor, Pos, Selection, mark_props, props_of, typing_props};
pub use page::{PageChange, Which};
pub use picture::{DrawingChange, PictureFile, Wrapping};
pub use store::read_aside;
pub use styles::{StyleDraft, leads_to};
pub use template::Paper;

/// Why a document could not be read, written or edited.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("This file is not a Word document, or it is protected by a password.")]
    NotDocx,
    #[error("This file unpacks to more than Write can open safely.")]
    TooLarge,
    #[error("The file is damaged: {0}")]
    Xml(String),
    #[error("The file's container is damaged: {0}")]
    Zip(String),
    #[error("The document could not be changed: {0}")]
    Edit(String),
}

pub type Result<T> = std::result::Result<T, Error>;
