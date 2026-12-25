//! PDF files of the document.
use crate::{Error, Session, file, guarded, natural_size, picture_file::picture_fits, read_picture, session_name};
use std::{path::Path, sync::Arc, time::SystemTime};
use write_doc::{Snapshot, package::Package};
use write_layout::{Area, Engine, Layout, What, fonts::Fonts};
use write_pdf::{Made, Pixels, Source, Wishes};

/// A PDF file that is yet to be made. It can be made on another thread.
pub struct MakingPdf {
    /// When the file says that it was made.
    pub time: SystemTime,
    layout: Arc<Layout>,
    /// To lay out the document again, when the window shows more than belongs on paper.
    fonts: Option<Fonts>,
    snapshot: Arc<Snapshot>,
    package: Package,
    wishes: Wishes,
    name: String,
}

impl Session {
    /// The number that a page has on paper, and how many there are, both without what is hidden there.
    /// When the window shows more, its pages can be others.
    pub fn on_paper(&self, page: usize) -> (usize, usize) {
        let shown = self.layout();
        if !self.reveals() {
            return (page, shown.pages.len());
        }
        let paper = Engine::new(self.fonts().clone()).layout(self.snapshot());
        let texts = shown.pages[page.min(shown.pages.len())..].iter().flat_map(|p| &p.items);
        let mut places = texts.filter(|i| i.area == Area::Body).flat_map(|i| match &i.what {
            What::Text { para, lines, .. } => {
                let (from, to) = (para.lines[lines.start].chars.start, para.lines[lines.end - 1].chars.end);
                (from..to).map(|at| (para.para.id, at as usize)).collect()
            }
            _ => vec![],
        });
        let there = places.find_map(|(id, at)| paper.cover(id, at..at + 1).first().map(|c| c.0));
        let last = paper.pages.len() - 1;
        (there.unwrap_or(last).min(last), last + 1)
    }

    /// Prepares to make a PDF file of the document as it is now.
    pub fn pdf(&mut self, wishes: Wishes) -> MakingPdf {
        // As with saving, what cannot be brought up to date stays as it was.
        _ = self.freshen();
        MakingPdf {
            time: SystemTime::now(),
            layout: self.layout().clone(),
            fonts: self.reveals().then(|| self.fonts().clone()),
            snapshot: self.snapshot().clone(),
            package: self.doc.package().clone(),
            wishes,
            name: self.name(),
        }
    }
}

impl MakingPdf {
    pub fn make(&self) -> Result<Made, Error> {
        let file = |part: &str| self.package.get(part).cloned();
        let pixels = |bytes: &[u8]| {
            let p = read_picture(bytes).ok()?.into_rgba8();
            Some(Pixels { width: p.width(), height: p.height(), rgba: p.into_raw() })
        };
        guarded(&self.name, || {
            let printed = self.fonts.clone().map(|f| Engine::new(f).layout(&self.snapshot));
            let source = Source {
                name: &self.name,
                time: self.time,
                layout: printed.as_ref().unwrap_or(&self.layout),
                snapshot: &self.snapshot,
                file: &file,
                fits: &picture_fits,
                pixels: &pixels,
                natural: &natural_size,
            };
            write_pdf::export(&source, &self.wishes).map_err(Error::Pdf)
        })
    }

    /// Makes the file and puts it in this place.
    pub fn save(&self, path: &Path) -> Result<Made, Error> {
        let made = self.make()?;
        file::replace(path, &made.bytes, false).map_err(|e| Error::NotSaved(session_name(path), e))?;
        Ok(made)
    }
}
