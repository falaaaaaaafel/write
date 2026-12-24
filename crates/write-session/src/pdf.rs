//! PDF files of the document.
use crate::{Error, Session, file, guarded, natural_size, picture_file::picture_fits, read_picture, session_name};
use std::{path::Path, sync::Arc, time::SystemTime};
use write_doc::{Snapshot, package::Package};
use write_layout::Layout;
use write_pdf::{Made, Pixels, Source, Wishes};

/// A PDF file that is yet to be made. It can be made on another thread.
pub struct MakingPdf {
    layout: Arc<Layout>,
    snapshot: Arc<Snapshot>,
    package: Package,
    wishes: Wishes,
    name: String,
}

impl Session {
    /// Prepares to make a PDF file of the document as it is now.
    pub fn pdf(&self, wishes: Wishes) -> MakingPdf {
        MakingPdf {
            layout: self.layout().clone(),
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
        let source = Source {
            name: &self.name,
            time: SystemTime::now(),
            layout: &self.layout,
            snapshot: &self.snapshot,
            file: &file,
            fits: &picture_fits,
            pixels: &pixels,
            natural: &natural_size,
        };
        guarded(&self.name, || write_pdf::export(&source, &self.wishes).map_err(Error::Pdf))
    }

    /// Makes the file and puts it in this place.
    pub fn save(&self, path: &Path) -> Result<Made, Error> {
        let made = self.make()?;
        file::replace(path, &made.bytes, false).map_err(|e| Error::NotSaved(session_name(path), e))?;
        Ok(made)
    }
}
