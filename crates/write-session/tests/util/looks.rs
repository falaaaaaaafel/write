//! What a page looks like once it is a PDF file and another program draws that.
use super::{changed, open};
use hayro::{RenderSettings, hayro_interpret::InterpreterSettings, hayro_syntax::Pdf, vello_cpu::Pixmap};
use write_session::{NewPicture, PdfWishes, Session};

/// How the first page looks, with two pixels for each point.
pub struct Seen(Pixmap);

pub fn seen(s: &mut Session) -> Seen {
    let pdf = Pdf::new(s.pdf(PdfWishes::default()).make().unwrap().bytes).unwrap();
    let mut all =
        hayro::render_pdf(&pdf, 2.0, InterpreterSettings::default(), &RenderSettings::default(), Some(0..=0)).unwrap();
    Seen(all.remove(0))
}

impl Seen {
    pub fn rgb(&self, x: f32, y: f32) -> [u8; 3] {
        let p = self.0.sample((x * 2.0) as u16, (y * 2.0) as u16);
        [p.r, p.g, p.b]
    }
    /// Left, top, right and bottom of all that is not white.
    pub fn extent(&self) -> [f32; 4] {
        let (w, h) = (self.0.width(), self.0.height());
        let mut all = [f32::MAX, f32::MAX, 0.0, 0.0];
        for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
            let p = self.0.sample(x, y);
            if u16::from(p.r) + u16::from(p.g) + u16::from(p.b) < 700 {
                let (x, y) = (f32::from(x) / 2.0, f32::from(y) / 2.0);
                all = [all[0].min(x), all[1].min(y), all[2].max(x + 0.5), all[3].max(y + 0.5)];
            }
        }
        all
    }
    /// The colour at a place on the page, in points.
    pub fn at(&self, x: f32, y: f32) -> &'static str {
        let [r, g, b] = self.rgb(x, y);
        let near = |a: u8, b: u8| a.abs_diff(b) < 40;
        let known = [
            ("white", (255, 255, 255)),
            ("black", (0, 0, 0)),
            ("red", (255, 0, 0)),
            ("green", (0, 255, 0)),
            ("blue", (0, 0, 255)),
            ("yellow", (255, 255, 0)),
        ];
        known.iter().find(|(_, c)| near(r, c.0) && near(g, c.1) && near(b, c.2)).map_or("another", |k| k.0)
    }
    pub fn all(&self, places: &[(f32, f32)]) -> Vec<&'static str> {
        places.iter().map(|(x, y)| self.at(*x, *y)).collect()
    }
}

/// The same document after something in its XML was replaced.
pub fn with(s: &Session, from: &str, to: &str) -> Session {
    changed(s, "word/document.xml", |xml, _| {
        assert!(xml.contains(from), "{from} is not in {xml}");
        xml.replace(from, to)
    })
}

/// Red and green above blue and yellow.
pub fn quarters() -> Vec<u8> {
    let mut i = image::RgbImage::new(96, 96);
    for (x, y, p) in i.enumerate_pixels_mut() {
        p.0 = match (x < 48, y < 48) {
            (true, true) => [255, 0, 0],
            (false, true) => [0, 255, 0],
            (true, false) => [0, 0, 255],
            (false, false) => [255, 255, 0],
        };
    }
    let mut out = std::io::Cursor::new(Vec::new());
    i.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

pub fn with_quarters(body: &str) -> Session {
    let mut s = open(body);
    s.insert_pictures(&[NewPicture::of(quarters()).unwrap()]).unwrap();
    s
}
