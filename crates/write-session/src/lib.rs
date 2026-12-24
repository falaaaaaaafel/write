//! An open document and everything that can be done with it. The window only shows what is here and
//! passes on what the user does, so all of it can be tested without one.
pub mod recent;
mod session;

pub use session::{Error, Session, session_name};
