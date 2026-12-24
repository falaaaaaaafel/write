//! Lays out a document the way Word does: lines, tables, pages.
//!
//! Rule numbers such as LH-01 refer to `docs/riset/03-aturan-tata-letak-word.md`.
mod engine;
mod flow;
pub mod fonts;
pub mod line;
pub mod object;
pub mod page;
pub mod section;
pub mod shape;
mod stack;
mod table;

pub use engine::Engine;
pub use flow::readable;
pub use page::{Area, Caret, Layout, Page, Placed, What};

use std::sync::Arc;
use write_doc::Snapshot;

impl Engine {
    /// Lays out the document. Paragraphs and tables that did not change since the last call are
    /// taken over from it.
    pub fn layout(&mut self, snap: &Arc<Snapshot>, before: Option<&Layout>) -> Layout {
        flow::layout(self, snap, before.map_or(1, |l| l.pages.len()))
    }
}
