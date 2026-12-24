//! Reads picture files, so that they can go into a document.
use crate::Error;
use image::{
    DynamicImage, ImageDecoder, ImageEncoder, ImageError, ImageFormat, ImageReader, Limits,
    codecs::{jpeg::JpegEncoder, png::PngEncoder},
    metadata::Orientation,
};
use std::{
    io::Cursor,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
};
use write_doc::PictureFile;

/// A picture that can be put in a document.
#[derive(Clone, Debug)]
pub struct NewPicture {
    pub(crate) file: PictureFile,
    /// Width and height in points, as the file has it.
    pub(crate) size: (f32, f32),
}

/// What pictures are meant for when they do not say how large they are.
const SCREEN: f32 = 96.0;
/// A picture may take this much memory while it is read.
const MOST: u64 = 1 << 30;
/// And it may have this many pixels, as each of them takes four bytes when it is drawn.
const PIXELS: u64 = 200_000_000;

/// Why a picture cannot be read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BadPicture {
    /// It is of a kind that Write does not know, or no picture at all.
    Unknown,
    /// It is cut short, or something in it is wrong.
    Damaged,
    TooLarge,
}

/// The kind of a picture. Only these are read, whatever else the library knows.
fn kind(bytes: &[u8]) -> Result<ImageFormat, BadPicture> {
    use ImageFormat::*;
    let known = |f: &ImageFormat| [Png, Jpeg, Gif, Bmp, Tiff, WebP, Ico].contains(f);
    image::guess_format(bytes).ok().filter(known).ok_or(BadPicture::Unknown)
}

/// Width and height in pixels.
pub fn picture_pixels(bytes: &[u8]) -> Option<(u32, u32)> {
    ImageReader::with_format(Cursor::new(bytes), kind(bytes).ok()?).into_dimensions().ok()
}

/// Begins to read a picture, unless what it says about itself asks for too much memory.
fn decoder(bytes: &[u8]) -> Result<impl ImageDecoder + '_, BadPicture> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), kind(bytes)?);
    let mut limits = Limits::default();
    limits.max_alloc = Some(MOST);
    reader.limits(limits);
    let decoder = reader.into_decoder().map_err(why)?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 {
        return Err(BadPicture::Damaged);
    }
    if u64::from(w) * u64::from(h) > PIXELS || decoder.total_bytes() > MOST {
        return Err(BadPicture::TooLarge);
    }
    Ok(decoder)
}

fn why(e: ImageError) -> BadPicture {
    match e {
        ImageError::Limits(_) => BadPicture::TooLarge,
        ImageError::Unsupported(_) => BadPicture::Unknown,
        _ => BadPicture::Damaged,
    }
}

/// Whether a picture can be read, as far as what it says about itself goes.
pub fn picture_fits(bytes: &[u8]) -> bool {
    careful(|| decoder(bytes).map(drop)).is_ok()
}

/// Reads all of a picture, the way its file has it.
pub fn read_picture(bytes: &[u8]) -> Result<DynamicImage, BadPicture> {
    careful(|| DynamicImage::from_decoder(decoder(bytes)?).map_err(why))
}

/// Anyone can make a picture that nobody has thought of. It must cost no more than itself.
fn careful<T>(f: impl FnOnce() -> Result<T, BadPicture>) -> Result<T, BadPicture> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(Err(BadPicture::Damaged))
}

impl NewPicture {
    pub fn read(path: &Path) -> Result<NewPicture, Error> {
        let name = crate::session_name(path);
        let bytes = crate::session::read_file(path)?;
        Self::of(bytes).map_err(|e| e.about(name))
    }

    /// A picture from the bytes of a file, when they are one that Write can read.
    pub fn of(bytes: Vec<u8>) -> Result<NewPicture, BadPicture> {
        careful(|| Self::make(bytes))
    }

    fn make(bytes: Vec<u8>) -> Result<NewPicture, BadPicture> {
        let format = kind(&bytes)?;
        let mut decoder = decoder(&bytes)?;
        let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
        let profile = decoder.icc_profile().ok().flatten();
        // Read as a whole, so that one that is cut short is not taken.
        let mut pixels = DynamicImage::from_decoder(decoder).map_err(why)?;
        let dpi = density(&bytes, format);
        let (ext, content_type) = match format {
            ImageFormat::Png => ("png", "image/png"),
            ImageFormat::Jpeg => ("jpeg", "image/jpeg"),
            ImageFormat::Gif => ("gif", "image/gif"),
            ImageFormat::Bmp => ("bmp", "image/bmp"),
            ImageFormat::Tiff => ("tiff", "image/tiff"),
            _ => ("", ""),
        };
        let upright = turn == Orientation::NoTransforms;
        // Word shows a photo the way the camera was held only when its pixels are that way.
        pixels.apply_orientation(turn);
        let file = if upright && !ext.is_empty() {
            PictureFile { ext, content_type, data: bytes }
        } else if format == ImageFormat::Jpeg {
            let mut data = Vec::new();
            let mut to = JpegEncoder::new_with_quality(&mut data, 95);
            if let Some(p) = profile {
                to.set_icc_profile(p).map_err(|_| BadPicture::Damaged)?;
            }
            pixels.write_with_encoder(to).map_err(why)?;
            PictureFile { ext, content_type, data }
        } else {
            let mut data = Vec::new();
            let mut to = PngEncoder::new(&mut data);
            if let Some(p) = profile {
                to.set_icc_profile(p).map_err(|_| BadPicture::Damaged)?;
            }
            pixels.write_with_encoder(to).map_err(why)?;
            PictureFile { ext: "png", content_type: "image/png", data }
        };
        // Turned by a quarter, the two directions change places.
        let dpi = if pixels_turned(turn) { (dpi.1, dpi.0) } else { dpi };
        let size = (pixels.width() as f32 / dpi.0 * 72.0, pixels.height() as f32 / dpi.1 * 72.0);
        Ok(NewPicture { file, size })
    }
}

impl BadPicture {
    /// The same in words, about the picture with this name.
    pub fn about(self, name: String) -> Error {
        match self {
            BadPicture::Unknown => Error::NotPicture(name),
            BadPicture::Damaged => Error::DamagedPicture(name),
            BadPicture::TooLarge => Error::LargePicture(name),
        }
    }
}

fn pixels_turned(o: Orientation) -> bool {
    use Orientation::*;
    matches!(o, Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH)
}

/// How large a picture is by its file, in points.
pub fn natural_size(bytes: &[u8]) -> Option<(f32, f32)> {
    let (w, h) = picture_pixels(bytes)?;
    let dpi = density(bytes, kind(bytes).ok()?);
    Some((w as f32 / dpi.0 * 72.0, h as f32 / dpi.1 * 72.0))
}

/// Pixels per inch, across and down.
fn density(b: &[u8], format: ImageFormat) -> (f32, f32) {
    let found = match format {
        ImageFormat::Png => png_density(b),
        ImageFormat::Jpeg => jpeg_density(b),
        ImageFormat::Tiff => tiff_density(b),
        ImageFormat::Bmp => per_meter(b.get(38..46), u32::from_le_bytes),
        _ => None,
    };
    found.filter(sound).unwrap_or((SCREEN, SCREEN))
}

fn sound((x, y): &(f32, f32)) -> bool {
    [x, y].iter().all(|d| (10.0..=4800.0).contains(*d))
}

/// Two numbers of pixels per metre.
fn per_meter(b: Option<&[u8]>, read: fn([u8; 4]) -> u32) -> Option<(f32, f32)> {
    let b = b?;
    let at = |i: usize| Some(read(b.get(i..i + 4)?.try_into().ok()?) as f32 * 0.0254);
    // 72 and 96 become whole again.
    let near = |d: f32| if (d - d.round()).abs() < 0.02 { d.round() } else { d };
    Some((near(at(0)?), near(at(4)?)))
}

fn png_density(b: &[u8]) -> Option<(f32, f32)> {
    let mut at = 8;
    loop {
        let len = u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize;
        match b.get(at + 4..at + 8)? {
            b"pHYs" if b.get(at + 16) == Some(&1) => return per_meter(b.get(at + 8..at + 16), u32::from_be_bytes),
            b"IDAT" | b"IEND" => return None,
            _ => at = at.checked_add(len)?.checked_add(12)?,
        }
    }
}

fn jpeg_density(b: &[u8]) -> Option<(f32, f32)> {
    // GB-07: many photos say both and not the same. Word goes by what the camera wrote.
    let (mut at, mut plain, mut camera) = (2, None, None);
    while b.get(at) == Some(&0xFF) {
        let kind = *b.get(at + 1)?;
        let len = usize::from(u16::from_be_bytes(b.get(at + 2..at + 4)?.try_into().ok()?));
        let body = b.get(at + 4..at + 2 + len)?;
        match kind {
            0xE0 if body.starts_with(b"JFIF\0") => {
                let n = |i: usize| Some(f32::from(u16::from_be_bytes(body.get(i..i + 2)?.try_into().ok()?)));
                match body.get(7)? {
                    1 => plain = Some((n(8)?, n(10)?)),
                    2 => plain = Some((n(8)? * 2.54, n(10)? * 2.54)),
                    _ => {}
                }
            }
            0xE1 if body.starts_with(b"Exif\0\0") => camera = tiff_density(&body[6..]),
            0xDA => break,
            _ => {}
        }
        at += 2 + len;
    }
    camera.filter(sound).or(plain)
}

/// From the first list of a TIFF file, which is also what cameras write into photos.
fn tiff_density(b: &[u8]) -> Option<(f32, f32)> {
    let little = b.starts_with(b"II");
    let short = |i: usize| -> Option<u16> {
        let v = b.get(i..i.checked_add(2)?)?.try_into().ok()?;
        Some(if little { u16::from_le_bytes(v) } else { u16::from_be_bytes(v) })
    };
    let long = |i: usize| -> Option<u32> {
        let v = b.get(i..i.checked_add(4)?)?.try_into().ok()?;
        Some(if little { u32::from_le_bytes(v) } else { u32::from_be_bytes(v) })
    };
    let list = long(4)? as usize;
    let (mut x, mut y, mut unit) = (None, None, 2);
    for n in 0..usize::from(short(list)?) {
        let e = list + 2 + n * 12;
        let part = || {
            let at = long(e + 8)? as usize;
            Some(long(at)? as f32 / long(at.checked_add(4)?)?.max(1) as f32)
        };
        match short(e)? {
            0x011A => x = part(),
            0x011B => y = part(),
            0x0128 => unit = short(e + 8)?,
            _ => {}
        }
    }
    let by = match unit {
        2 => 1.0,
        3 => 2.54,
        _ => return None,
    };
    Some((x? * by, y? * by))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::codecs::jpeg::PixelDensity;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        DynamicImage::new_rgb8(w, h).write_with_encoder(PngEncoder::new(&mut out)).unwrap();
        out
    }

    fn jpeg(w: u32, h: u32, dpi: u16) -> Vec<u8> {
        let mut out = Vec::new();
        let mut to = JpegEncoder::new(&mut out);
        to.set_pixel_density(PixelDensity::dpi(dpi));
        DynamicImage::new_rgb8(w, h).write_with_encoder(to).unwrap();
        out
    }

    /// What a camera adds: how it was held, and how large the photo is.
    fn exif(turn: u8, dpi: u32) -> Vec<u8> {
        let mut t = b"II*\0\x08\0\0\0\x04\0".to_vec();
        let mut entry = |tag: u16, kind: u16, value: u32| {
            t.extend(tag.to_le_bytes());
            t.extend(kind.to_le_bytes());
            t.extend(1u32.to_le_bytes());
            t.extend(value.to_le_bytes());
        };
        entry(0x0112, 3, turn.into());
        entry(0x011A, 5, 62);
        entry(0x011B, 5, 62);
        entry(0x0128, 3, 2);
        t.extend([0; 4]);
        t.extend(dpi.to_le_bytes());
        t.extend(1u32.to_le_bytes());
        let mut out = vec![0xFF, 0xE1];
        out.extend((t.len() as u16 + 8).to_be_bytes());
        out.extend(b"Exif\0\0");
        out.extend(t);
        out
    }

    #[test]
    fn a_picture_is_as_large_as_it_says() {
        let p = NewPicture::of(png(192, 96)).unwrap();
        assert_eq!((p.size, p.file.ext), ((144.0, 72.0), "png"));
        assert_eq!(NewPicture::of(jpeg(300, 600, 300)).unwrap().size, (72.0, 144.0));

        // 300 pixels per inch, which PNG counts by the metre.
        let mut with = png(300, 300);
        let mut chunk = b"\0\0\0\x09pHYs".to_vec();
        chunk.extend(11811u32.to_be_bytes().repeat(2));
        chunk.push(1);
        chunk.extend(crc(&chunk[4..]).to_be_bytes());
        with.splice(33..33, chunk);
        assert_eq!(natural_size(&with), Some((72.0, 72.0)));
        assert_eq!(NewPicture::of(with).unwrap().size, (72.0, 72.0));
    }

    fn crc(b: &[u8]) -> u32 {
        !b.iter().fold(!0u32, |c, b| {
            (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 })
        })
    }

    #[test]
    fn a_photo_stands_upright() {
        let mut photo = jpeg(40, 20, 72);
        // The camera's own words take the place of the ones before.
        let old = 2 + usize::from(u16::from_be_bytes([photo[4], photo[5]]));
        photo.splice(2..2 + old, exif(6, 144));
        let p = NewPicture::of(photo).unwrap();
        assert_eq!(p.size, (10.0, 20.0));
        let again = image::load_from_memory(&p.file.data).unwrap();
        assert_eq!((again.width(), again.height()), (20, 40));
        assert_eq!(p.file.ext, "jpeg");
        // Measured in Word: with both, it goes by those of the camera.
        let mut both = jpeg(40, 20, 72);
        let old = 2 + usize::from(u16::from_be_bytes([both[4], both[5]]));
        both.splice(2 + old..2 + old, exif(1, 144));
        assert_eq!(natural_size(&both), Some((20.0, 10.0)));
        both.splice(2 + old..both.len(), [exif(1, 0), jpeg(40, 20, 72)[2 + old..].to_vec()].concat());
        assert_eq!(natural_size(&both), Some((40.0, 20.0)), "a camera that says nothing useful");
    }

    #[test]
    fn other_kinds_become_png() {
        let mut out = Cursor::new(Vec::new());
        DynamicImage::new_rgba8(9, 6).write_to(&mut out, ImageFormat::WebP).unwrap();
        let p = NewPicture::of(out.into_inner()).unwrap();
        assert_eq!(p.file.ext, "png");
        assert_eq!(image::guess_format(&p.file.data).unwrap(), ImageFormat::Png);
        assert_eq!(NewPicture::of(b"not a picture".to_vec()).err(), Some(BadPicture::Unknown));
        let whole = png(50, 50);
        assert_eq!(NewPicture::of(whole[..whole.len() / 2].to_vec()).err(), Some(BadPicture::Damaged));
    }

    #[test]
    fn a_picture_that_says_it_is_huge() {
        let of = |w: u32, h: u32, depth: u8, colour: u8| {
            let chunk = |name: &[u8], data: &[u8]| {
                let all = [name, data].concat();
                [&(data.len() as u32).to_be_bytes()[..], &all, &crc(&all).to_be_bytes()].concat()
            };
            let header = [&w.to_be_bytes()[..], &h.to_be_bytes(), &[depth, colour, 0, 0, 0]].concat();
            let parts = [chunk(b"IHDR", &header), chunk(b"IDAT", &[0x78, 0x9c]), chunk(b"IEND", &[])];
            [&b"\x89PNG\r\n\x1a\n"[..], &parts.concat()].concat()
        };
        assert_eq!(NewPicture::of(of(1_000_000, 1_000_000, 8, 6)).err(), Some(BadPicture::TooLarge));
        // One bit for each dot in the file, but four bytes on the screen.
        assert_eq!(read_picture(&of(32_768, 32_768, 1, 0)).err(), Some(BadPicture::TooLarge));
        assert_eq!(read_picture(&of(100, 100, 8, 6)).err(), Some(BadPicture::Damaged));
        assert_eq!(picture_pixels(&of(100, 50, 8, 6)), Some((100, 50)));
    }

    #[test]
    fn kinds_that_other_programs_brought_along_are_not_read() {
        // The window system uses the same library for more kinds.
        for bytes in [&b"qoif\0\0\0\x01\0\0\0\x01\x04\0"[..], b"v/1\x01\x02\0\0\0", b"farbfeld\0\0\0\x01"] {
            assert_eq!(read_picture(bytes).err(), Some(BadPicture::Unknown));
        }
    }

    #[test]
    fn broken_words_about_size_do_no_harm() {
        for cut in 0..80 {
            let e = exif(1, 0);
            tiff_density(&e[10..e.len().min(10 + cut)]);
            jpeg_density(&[&[0xFF, 0xD8][..], &e[..e.len().min(cut)]].concat());
            let p = png(3, 3);
            png_density(&p[..cut.min(p.len())]);
        }
        assert_eq!(tiff_density(b"II*\0\xFF\xFF\xFF\xFF"), None);
    }
}
