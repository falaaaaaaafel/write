//! An open document and everything that can be done with it. The window only shows what is here and
//! passes on what the user does, so all of it can be tested without one.
mod caret;
mod file;
pub mod recent;
mod safety;
mod session;
mod typing;

pub use caret::{Motion, Unit};
pub use file::{Saved, Saving, with_extension};
pub use safety::{Lost, Safety};
pub use session::{Error, Session, session_name};
