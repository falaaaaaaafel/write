//! Fonts and pictures for a file, with a way around those that cannot be put into it as they are.
use crate::Source;
use krilla::{image::Image, text::Font};
use std::{collections::HashMap, sync::Arc};

pub struct Stock<'a> {
    source: &'a Source<'a>,
    /// The fonts by their number, once they were needed.
    fonts: Vec<Option<Option<Typeface>>>,
    /// The pictures by the part they are in, or `None` for one that cannot be read.
    pictures: HashMap<Arc<str>, Option<Picture>>,
}

/// A font, or the shapes of its letters when it may not or cannot be put into the file.
#[derive(Clone)]
pub struct Typeface {
    pub font: Font,
    pub outlined: bool,
}

#[derive(Clone)]
struct Picture {
    image: Image,
    /// Whether it goes into the file as it is, instead of pixel by pixel.
    whole: bool,
}

impl<'a> Stock<'a> {
    pub fn new(source: &'a Source<'a>) -> Self {
        Stock { source, fonts: vec![None; source.layout.faces.len()], pictures: HashMap::new() }
    }

    pub fn typeface(&mut self, n: usize) -> Option<Typeface> {
        let face = &self.source.layout.faces[n];
        let read = || {
            let font = Font::new(face.data.clone().into(), face.index)?;
            Some(Typeface { font, outlined: face.restricted })
        };
        self.fonts[n].get_or_insert_with(read).clone()
    }

    pub fn picture(&mut self, part: &Arc<str>) -> Option<Image> {
        if let Some(p) = self.pictures.get(part) {
            return p.as_ref().map(|p| p.image.clone());
        }
        let bytes = (self.source.file)(part);
        let whole = bytes
            .as_ref()
            .filter(|b| (self.source.fits)(b))
            .and_then(as_it_is)
            .map(|image| Picture { image, whole: true });
        let new = whole.or_else(|| self.pixels(part));
        self.pictures.entry(part.clone()).or_insert(new).as_ref().map(|p| p.image.clone())
    }

    fn pixels(&self, part: &str) -> Option<Picture> {
        let p = (self.source.pixels)(&(self.source.file)(part)?)?;
        Some(Picture { image: Image::from_rgba8(p.rgba, p.width, p.height), whole: false })
    }

    /// Finds another way for a picture, and returns whether there may be one.
    pub fn do_without_picture(&mut self, bad: &Image) -> bool {
        let mut all = self.pictures.iter();
        let Some((part, was_whole)) = all.find_map(|(part, p)| {
            let p = p.as_ref().filter(|p| p.image == *bad)?;
            Some((part.clone(), p.whole))
        }) else {
            return false;
        };
        let new = was_whole.then(|| self.pixels(&part)).flatten();
        self.pictures.insert(part, new);
        true
    }

    /// From now on only the shapes of the letters of a font are used. It returns whether that is new.
    pub fn do_without_font(&mut self, bad: &Font) -> bool {
        let mut all = self.fonts.iter_mut().flatten().flatten();
        let Some(face) = all.find(|l| l.font == *bad) else { return false };
        !std::mem::replace(&mut face.outlined, true)
    }
}

/// PNG and JPEG files can be put into a PDF file without a change.
fn as_it_is(bytes: &Arc<[u8]>) -> Option<Image> {
    let data = || bytes.to_vec().into();
    match &bytes[..] {
        [0x89, b'P', b'N', b'G', ..] => Image::from_png(data(), false).ok(),
        // Those for printing have their colours in four parts, which programs show in different ways.
        [0xFF, 0xD8, 0xFF, ..] if jpeg_parts(bytes) != Some(4) => Image::from_jpeg(data(), false).ok(),
        _ => None,
    }
}

/// In how many parts a JPEG file has its colours.
fn jpeg_parts(bytes: &[u8]) -> Option<u8> {
    let mut at = 2;
    loop {
        let [0xFF, kind, high, low] = *bytes.get(at..at + 4)? else { return None };
        // The start of the picture itself, in one of its many ways.
        if matches!(kind, 0xC0..=0xCF) && !matches!(kind, 0xC4 | 0xC8 | 0xCC) {
            return bytes.get(at + 9).copied();
        }
        at += 2 + usize::from(u16::from_be_bytes([high, low]));
    }
}
