//! Lays out a document the way Word does: lines, tables, pages.
//!
//! Rule numbers such as LH-01 refer to `docs/riset/03-aturan-tata-letak-word.md`.
mod chapters;
mod cut;
pub mod draw;
mod engine;
mod flow;
pub mod fonts;
mod leader;
pub mod line;
pub mod object;
pub mod page;
mod past;
mod rtl;
mod running;
pub mod section;
pub mod shape;
mod stack;
mod structure;
mod table;

pub use engine::Engine;
pub use flow::readable;
pub use object::Rect;
pub use page::{Area, Caret, CellAt, DrawingAt, Layout, LineAt, Origin, Page, Placed, What};
pub use section::Start;
pub use stack::Part;
pub use structure::{Break, BreakAt, Held, HoldAt, MarginAt, SectionAt, Structure};
pub use table::{RowBox, stronger};

use std::sync::Arc;
use write_doc::Snapshot;

impl Engine {
    /// Lays out the document. Pages, paragraphs and tables that did not change since the last call
    /// are taken over from it.
    pub fn layout(&mut self, snap: &Arc<Snapshot>) -> Layout {
        flow::layout(self, snap)
    }

    /// Lays out something else with the same fonts. What is known about the document stays.
    pub fn aside(&mut self, snap: &Arc<Snapshot>) -> Layout {
        let mut other = self.beside();
        let out = flow::layout(&mut other, snap);
        self.fonts = other.fonts;
        out
    }
}
