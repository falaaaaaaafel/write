//! An open document and everything that can be done with it. The window only shows what is here and
//! passes on what the user does, so all of it can be tested without one.
mod caret;
mod file;
mod find;
mod format;
mod heard;
mod look;
mod pages;
mod pdf;
mod picture_file;
mod pictures;
pub mod recent;
mod safety;
mod session;
mod tables;
mod typing;

pub use caret::{Marked, Motion, Unit};
pub use file::{DOCUMENTS, Saved, Saving, private_folder, with_extension};
pub use find::Query;
pub use format::{Numbers, StyleChoice};
pub use heard::{Drawing, InCell, Line, Step, Told};
pub use look::{Look, Toggle};
pub use pages::Margin;
pub use pdf::MakingPdf;
pub use picture_file::{BadPicture, NewPicture, natural_size, picture_pixels, read_picture};
pub use pictures::{Layer, Picture};
pub use safety::{Lost, Safety};
pub use session::{Error, Session, guarded, session_name};
pub use tables::{Hold, TableLook, TableSpot};
pub use write_pdf::{Made as MadePdf, Wishes as PdfWishes};
