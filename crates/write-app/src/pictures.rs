//! Pictures in the document, and what else has to be painted before the window can draw it: blends, and pictures
//! that are turned or cut out along an outline. It happens in the background, at the size they are shown.
use crate::theme::on_page;
use gpui::{App, EntityId, RenderImage, Window};
use image::{Frame, RgbaImage, imageops};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    panic::{AssertUnwindSafe, catch_unwind},
    rc::{Rc, Weak},
    sync::Arc,
};
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, IntSize, LinearGradient, Mask, Paint, Path, PathBuilder, Pattern,
    Pixmap, Point, RadialGradient, Shader, SpreadMode, Transform,
};
use write_layout::object::{Blend, Image, Rect, Run, Step, Tone};
use write_session::{natural_size, picture_pixels, read_picture};

/// Something that is painted at its own size. Its places are in points from the corner of the area it is for.
pub struct Cut {
    pub what: Ink,
    pub steps: Vec<Step>,
    /// How large the area is.
    pub size: (f32, f32),
    /// Clockwise, in degrees.
    pub turn: f32,
}

#[derive(Clone)]
pub enum Ink {
    Picture(Image),
    Blend(Arc<Blend>),
}

impl Cut {
    fn area(&self) -> Rect {
        Rect::new(0.0, 0.0, self.size.0, self.size.1)
    }

    /// The smallest upright box around it. Outlines can stand out of their area.
    pub fn bounds(&self) -> Rect {
        let (mut low, mut high) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        // The points that bend a curve are around it.
        for (x, y) in self.steps.iter().flat_map(Step::points) {
            low = (low.0.min(x), low.1.min(y));
            high = (high.0.max(x), high.1.max(y));
        }
        if low.0 > high.0 { Rect::default() } else { Rect::new(low.0, low.1, high.0 - low.0, high.1 - low.1) }
    }

    /// Every number that it depends on, so that equal wishes are found again.
    fn exactly(&self) -> Arc<[u32]> {
        let mut all = vec![self.size.0, self.size.1, self.turn];
        if let Ink::Picture(i) = &self.what {
            all.extend([i.crop.top, i.crop.left, i.crop.bottom, i.crop.right]);
            all.extend(i.tiles.map_or([0.0, 0.0], |(x, y)| [x, y]));
        }
        for s in &self.steps {
            match *s {
                Step::Move(x, y) => all.extend([1.0, x, y]),
                Step::Line(x, y) => all.extend([2.0, x, y]),
                Step::Quad(a, b, x, y) => all.extend([3.0, a, b, x, y]),
                Step::Cubic(a, b, c, d, x, y) => all.extend([4.0, a, b, c, d, x, y]),
                Step::Close => all.push(5.0),
            }
        }
        all.into_iter().map(f32::to_bits).collect()
    }
}

/// What is asked for, at whatever size.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    of: Of,
    /// Empty for a picture that is drawn as it is.
    exactly: Arc<[u32]>,
}

/// How many times a picture as it is gets halved, or how wide something is painted.
type Size = u32;

#[derive(Clone, PartialEq, Eq, Hash)]
enum Of {
    /// `lit` puts white paper behind what is see-through, for pages that are dark.
    Picture {
        part: Arc<str>,
        flip: (bool, bool),
        tone: Tone,
        lit: bool,
    },
    Blend(Arc<Blend>),
}

/// What is to be done in the background.
struct Job {
    bytes: Option<Arc<[u8]>>,
    cut: Option<Cut>,
}

enum Slot {
    Loading(Vec<EntityId>),
    Ready { image: Arc<RenderImage>, bytes: usize, used: u64 },
    Bad { used: u64 },
}

pub enum Picture {
    Ready(Arc<RenderImage>),
    Loading,
    /// It cannot be read, or its kind is not supported.
    Bad,
}

/// Memory for decoded pictures. Those not seen for the longest time are dropped first.
const ROOM: usize = 384 << 20;
/// The longest side the graphics card takes without trouble.
const LONGEST: u32 = 4096;

#[derive(Default)]
struct Inner {
    slots: HashMap<Key, BTreeMap<Size, Slot>>,
    sizes: HashMap<Arc<str>, Option<(u32, u32)>>,
    clock: u64,
    /// What is to be read, and how many are being read.
    waiting: Vec<(Key, Size, Job)>,
    busy: usize,
}

/// How many pictures are read side by side.
const AT_ONCE: usize = 3;

type Files = dyn Fn(&str) -> Option<Arc<[u8]>>;

pub struct Pictures {
    inner: Rc<RefCell<Inner>>,
    files: Box<Files>,
}

impl Pictures {
    /// `files` gives the bytes of a file inside the document.
    pub fn new(files: impl Fn(&str) -> Option<Arc<[u8]>> + 'static) -> Self {
        Pictures { inner: Rc::default(), files: Box::new(files) }
    }

    /// A picture as it is, for drawing it `width` device pixels wide. When it is not ready, the view that is being
    /// drawn is told once it is.
    pub fn whole(&self, i: &Image, width: f32, window: &mut Window, cx: &mut App) -> Picture {
        let Some(size) = self.size(&i.part) else { return Picture::Bad };
        let of = Of::Picture { part: i.part.clone(), flip: i.flip, tone: i.tone, lit: on_page().dark };
        let key = Key { of, exactly: [].into() };
        self.get(key, level(size, width), || Some(Job { bytes: Some((self.files)(&i.part)?), cut: None }), window, cx)
    }

    /// Something that is painted for this, `width` device pixels wide.
    pub fn cut(&self, cut: Cut, width: f32, window: &mut Window, cx: &mut App) -> Picture {
        let (of, part) = match &cut.what {
            Ink::Picture(i) if self.size(&i.part).is_none() => return Picture::Bad,
            Ink::Picture(i) => (
                Of::Picture { part: i.part.clone(), flip: i.flip, tone: i.tone, lit: on_page().dark },
                Some(i.part.clone()),
            ),
            Ink::Blend(b) => (Of::Blend(b.clone()), None),
        };
        let key = Key { of, exactly: cut.exactly() };
        self.get(
            key,
            next_width(width),
            || Some(Job { bytes: part.and_then(|p| (self.files)(&p)), cut: Some(cut) }),
            window,
            cx,
        )
    }

    /// How many pixels a picture has.
    fn size(&self, part: &Arc<str>) -> Option<(u32, u32)> {
        let known = self.inner.borrow().sizes.get(part).copied();
        known.unwrap_or_else(|| {
            let size = (self.files)(part).and_then(|b| picture_pixels(&b));
            self.inner.borrow_mut().sizes.insert(part.clone(), size);
            size
        })
    }

    fn get(
        &self,
        key: Key,
        size: Size,
        job: impl FnOnce() -> Option<Job>,
        window: &mut Window,
        cx: &mut App,
    ) -> Picture {
        let mut inner = self.inner.borrow_mut();
        inner.clock += 1;
        let (clock, view) = (inner.clock, window.current_view());
        match inner.slots.get_mut(&key).and_then(|sizes| sizes.get_mut(&size)) {
            Some(Slot::Ready { image, used, .. }) => {
                *used = clock;
                return Picture::Ready(image.clone());
            }
            Some(Slot::Bad { used }) => {
                *used = clock;
                return Picture::Bad;
            }
            Some(Slot::Loading(views)) => {
                if !views.contains(&view) {
                    views.push(view);
                }
            }
            None => {
                let Some(job) = job() else { return Picture::Bad };
                inner.slots.entry(key.clone()).or_default().insert(size, Slot::Loading(vec![view]));
                inner.waiting.push((key.clone(), size, job));
                inner.load(Rc::downgrade(&self.inner), cx);
            }
        }
        // Until then a smaller or larger one will do.
        let ready = inner.slots.get(&key).into_iter().flatten().filter_map(|(other, s)| match s {
            Slot::Ready { image, .. } => Some((other.abs_diff(size), image)),
            _ => None,
        });
        ready.min_by_key(|r| r.0).map_or(Picture::Loading, |(_, i)| Picture::Ready(i.clone()))
    }
}

impl Inner {
    /// Reads what waits, a few at a time, as each can take a lot of memory. What was asked for last is
    /// most likely what is looked at now.
    fn load(&mut self, me: Weak<RefCell<Inner>>, cx: &mut App) {
        while self.busy < AT_ONCE
            && let Some((key, size, job)) = self.waiting.pop()
        {
            self.busy += 1;
            let (wish, me) = (key.clone(), me.clone());
            let work = cx
                .background_executor()
                .spawn(async move { catch_unwind(AssertUnwindSafe(|| make(&wish, size, &job))).ok().flatten() });
            cx.spawn(async move |cx| {
                let image = work.await;
                cx.update(|cx| {
                    let Some(inner) = me.upgrade() else { return };
                    let mut inner = inner.borrow_mut();
                    inner.busy -= 1;
                    inner.arrived(key, size, image, cx);
                    inner.load(me, cx);
                });
            })
            .detach();
        }
    }

    fn arrived(&mut self, key: Key, size: Size, image: Option<RgbaImage>, cx: &mut App) {
        let used = self.clock;
        let slot = image.map_or(Slot::Bad { used }, |i| {
            let bytes = i.as_raw().len();
            Slot::Ready { image: Arc::new(RenderImage::new(vec![Frame::new(i)])), bytes, used }
        });
        if let Some(Slot::Loading(views)) = self.slots.entry(key).or_default().insert(size, slot) {
            views.into_iter().for_each(|v| cx.notify(v));
        }
        for image in self.make_room() {
            cx.drop_image(image, None);
        }
    }

    fn make_room(&mut self) -> Vec<Arc<RenderImage>> {
        let all = self.slots.iter().flat_map(|(k, sizes)| sizes.iter().map(move |(size, s)| (k, *size, s)));
        // An outline with many steps takes memory too, whether or not something came of it.
        let done = all.filter_map(|(k, size, s)| match s {
            Slot::Ready { bytes, used, .. } => Some((*used, *bytes + 4 * k.exactly.len(), k.clone(), size)),
            Slot::Bad { used } => Some((*used, 4 * k.exactly.len(), k.clone(), size)),
            Slot::Loading(_) => None,
        });
        let mut done: Vec<(u64, usize, Key, Size)> = done.collect();
        done.sort_by_key(|r| std::cmp::Reverse(r.0));
        let mut sum = 0;
        let mut out = Vec::new();
        for (n, (_, bytes, key, size)) in done.into_iter().enumerate() {
            sum += bytes;
            // What was drawn just now stays, however large it is.
            if sum <= ROOM || n <= 8 {
                continue;
            }
            let Some(sizes) = self.slots.get_mut(&key) else { continue };
            if let Some(Slot::Ready { image, .. }) = sizes.remove(&size) {
                out.push(image);
            }
            if sizes.is_empty() {
                self.slots.remove(&key);
            }
        }
        out
    }
}

fn level(size: (u32, u32), width: f32) -> Size {
    let mut n = 0;
    while n < 12 && (size.0 >> (n + 1)) as f32 >= width.max(1.0) {
        n += 1;
    }
    while size.0.max(size.1) >> n > LONGEST {
        n += 1;
    }
    n
}

/// The next of the widths that things are painted at. They are a quarter apart, so that not every step of zooming
/// asks for another one.
fn next_width(width: f32) -> Size {
    let n = (width.max(1.0).ln() / 1.25f32.ln()).ceil();
    1.25f32.powf(n).ceil().min(LONGEST as f32) as u32
}

/// Makes what the window system draws, with the parts of each pixel as it wants them: blue, green, red, alpha.
fn make(key: &Key, size: Size, job: &Job) -> Option<RgbaImage> {
    let bytes = job.bytes.as_deref();
    let mut image = match (&job.cut, &key.of) {
        (Some(cut), of) => painted(cut, size, bytes, matches!(of, Of::Picture { lit: true, .. }))?,
        (None, Of::Picture { flip, tone, lit, .. }) => {
            let mut i = shrink(read_picture(bytes?).ok()?.into_rgba8(), 1 << size);
            tone.apply(&mut i);
            if *lit {
                on_white(&mut i);
            }
            if flip.0 {
                imageops::flip_horizontal_in_place(&mut i);
            }
            if flip.1 {
                imageops::flip_vertical_in_place(&mut i);
            }
            i
        }
        (None, Of::Blend(_)) => return None,
    };
    image.pixels_mut().for_each(|p| p.0.swap(0, 2));
    Some(image)
}

fn on_white(i: &mut RgbaImage) {
    for p in i.pixels_mut().filter(|p| p.0[3] < 255) {
        let part = f32::from(p.0[3]) / 255.0;
        let [r, g, b] = [p.0[0], p.0[1], p.0[2]].map(|v| (f32::from(v) * part + 255.0 * (1.0 - part)).round() as u8);
        p.0 = [r, g, b, 255];
    }
}

/// Paints something `width` pixels wide.
fn painted(cut: &Cut, width: u32, bytes: Option<&[u8]>, lit: bool) -> Option<RgbaImage> {
    let (area, box_) = (cut.area(), cut.bounds());
    if box_.w <= 0.0 || box_.h <= 0.0 {
        return None;
    }
    let scale = (width as f32 / box_.w).min(LONGEST as f32 / box_.h);
    let (w, h) = ((box_.w * scale).ceil().max(1.0) as u32, (box_.h * scale).ceil().max(1.0) as u32);
    // From points to pixels.
    let paper = Transform::from_translate(-box_.x, -box_.y).post_scale(w as f32 / box_.w, h as f32 / box_.h);
    let (x, y) = area.middle();
    let turned = paper.pre_rotate_at(cut.turn, x, y);
    let path = path(&cut.steps)?;
    let mut all = Pixmap::new(w, h)?;
    let mut fill = |shader: Shader, mask: Option<&Mask>| {
        let paint = Paint { shader, ..Paint::default() };
        all.fill_path(&path, &paint, FillRule::Winding, paper, mask);
    };
    match &cut.what {
        Ink::Blend(b) => {
            // The shader goes through the same transform as the path.
            let side = IntSize::from_wh(Blend::SIDE, Blend::SIDE)?;
            let frames = matches!(b.run, Run::Frames(..)).then(|| Pixmap::from_vec(premultiplied(b.pixels()), side));
            match frames.flatten() {
                Some(p) => {
                    let own = Transform::from_scale(area.w / Blend::SIDE as f32, area.h / Blend::SIDE as f32);
                    let own = if b.turns { own.post_concat(Transform::from_rotate_at(cut.turn, x, y)) } else { own };
                    fill(Pattern::new(p.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, 1.0, own), None);
                }
                None => fill(blend(b, area, cut.turn)?, None),
            }
        }
        Ink::Picture(i) => {
            let place = i.whole(area);
            let bytes = bytes?;
            let mut pixels = read_picture(bytes).ok()?.into_rgba8();
            // How large it is on the page. Tiles have their own size.
            let (own_w, own_h) = match i.tiles {
                Some((sx, sy)) => natural_size(bytes).map(|(w, h)| ((w * sx).max(0.5), (h * sy).max(0.5)))?,
                None => (place.w, place.h),
            };
            let halve = level(pixels.dimensions(), own_w * scale);
            pixels = shrink(pixels, 1 << halve);
            i.tone.apply(&mut pixels);
            if lit {
                on_white(&mut pixels);
            }
            let (pw, ph) = pixels.dimensions();
            let source = Pixmap::from_vec(premultiplied(pixels.into_raw()), IntSize::from_wh(pw, ph)?)?;
            let (kx, ky) = (own_w / pw as f32, own_h / ph as f32);
            let lies = match i.tiles {
                Some(_) => Transform::from_scale(kx, ky),
                None => {
                    let side = |mirrored, k: f32, near, far| if mirrored { (-k, far) } else { (k, near) };
                    let (sx, x) = side(i.flip.0, kx, place.x, place.right());
                    let (sy, y) = side(i.flip.1, ky, place.y, place.bottom());
                    Transform::from_row(sx, 0.0, 0.0, sy, x, y)
                }
            };
            // The path has been turned already, the picture has not.
            let lies = lies.post_concat(Transform::from_rotate_at(cut.turn, x, y));
            let spread = if i.tiles.is_some() { SpreadMode::Repeat } else { SpreadMode::Pad };
            // Beside a picture that does not reach all sides there is nothing.
            let gaps =
                i.tiles.is_none() && [i.crop.top, i.crop.left, i.crop.bottom, i.crop.right].iter().any(|c| *c < 0.0);
            let mask = gaps.then(|| {
                let mut mask = Mask::new(w, h)?;
                let lies = tiny_skia::Rect::from_xywh(place.x, place.y, place.w, place.h)?;
                mask.fill_path(&PathBuilder::from_rect(lies), FillRule::Winding, true, turned);
                Some(mask)
            });
            fill(Pattern::new(source.as_ref(), spread, FilterQuality::Bilinear, 1.0, lies), mask.flatten().as_ref());
        }
    }
    RgbaImage::from_raw(w, h, all.take_demultiplied())
}

/// What is see-through has less of its colour here.
fn premultiplied(mut pixels: Vec<u8>) -> Vec<u8> {
    for p in pixels.as_chunks_mut::<4>().0 {
        let a = u16::from(p[3]);
        p[..3].iter_mut().for_each(|c| *c = ((u16::from(*c) * a + 127) / 255) as u8);
    }
    pixels
}

fn blend(b: &Blend, area: Rect, turn: f32) -> Option<Shader<'static>> {
    let color = |s: &write_layout::object::Stop| Color::from_rgba8(s.color.0, s.color.1, s.color.2, s.alpha);
    let stops: Vec<_> = b.stops.iter().map(|s| GradientStop::new(f32::from(s.at) / 1000.0, color(s))).collect();
    let point = |(x, y)| Point::from_xy(x, y);
    let all = match b.run {
        Run::Along(_) => {
            let (from, to) = b.ends(area, turn);
            LinearGradient::new(point(from), point(to), stops, SpreadMode::Pad, Transform::identity())
        }
        _ => {
            let (at, radius) = Blend::circle(area);
            RadialGradient::new(point(at), 0.0, point(at), radius, stops, SpreadMode::Pad, Transform::identity())
        }
    };
    all.or_else(|| Some(Shader::SolidColor(color(b.stops.first()?))))
}

fn path(steps: &[Step]) -> Option<Path> {
    let mut p = PathBuilder::new();
    for s in steps {
        match *s {
            Step::Move(x, y) => p.move_to(x, y),
            Step::Line(x, y) => p.line_to(x, y),
            Step::Quad(a, b, x, y) => p.quad_to(a, b, x, y),
            Step::Cubic(a, b, c, d, x, y) => p.cubic_to(a, b, c, d, x, y),
            Step::Close => p.close(),
        }
    }
    p.finish()
}

/// Averages blocks of `by` by `by` pixels.
fn shrink(i: RgbaImage, by: u32) -> RgbaImage {
    if by == 1 {
        return i;
    }
    let (w, h) = i.dimensions();
    let (w2, h2) = (w.div_ceil(by), h.div_ceil(by));
    let mut sums = vec![[0u64; 4]; (w2 * h2) as usize];
    for (y, row) in i.rows().enumerate() {
        let line = (y as u32 / by * w2) as usize;
        for (x, p) in row.enumerate() {
            let s = &mut sums[line + x / by as usize];
            let a = u64::from(p.0[3]);
            // See-through pixels must not lend their colour.
            (0..3).for_each(|n| s[n] += u64::from(p.0[n]) * a);
            s[3] += a;
        }
    }
    RgbaImage::from_fn(w2, h2, |x, y| {
        let s = sums[(y * w2 + x) as usize];
        let count = u64::from((w - x * by).min(by) * (h - y * by).min(by));
        let c = |n: usize| s[n].checked_div(s[3]).unwrap_or(0) as u8;
        image::Rgba([c(0), c(1), c(2), (s[3] / count) as u8])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use write_doc::format::{Edges, Rgb};
    use write_layout::object::{Outline, Stop};

    #[test]
    fn shrinking_keeps_colour_at_see_through_edges() {
        let mut i = RgbaImage::from_pixel(4, 4, Rgba([200, 100, 50, 255]));
        i.put_pixel(0, 0, Rgba([0, 0, 0, 0]));
        let s = shrink(i, 2);
        assert_eq!(s.dimensions(), (2, 2));
        assert_eq!(s.get_pixel(1, 1).0, [200, 100, 50, 255]);
        assert_eq!(s.get_pixel(0, 0).0, [200, 100, 50, 191]);
    }

    /// Left half red, right half blue.
    fn two_halves() -> Vec<u8> {
        let i = RgbaImage::from_fn(40, 20, |x, _| Rgba(if x < 20 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }));
        let mut out = std::io::Cursor::new(Vec::new());
        i.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn picture(outline: Outline, turn: f32) -> Cut {
        let image = Image {
            part: "p".into(),
            crop: Edges::default(),
            turn,
            flip: (false, false),
            line: None,
            outline,
            tone: Tone::default(),
            tiles: None,
        };
        cut(Ink::Picture(image.clone()), &image.outline, turn)
    }

    fn cut(what: Ink, outline: &Outline, turn: f32) -> Cut {
        let size = (40.0, 20.0);
        Cut { what, steps: outline.steps(Rect::new(0.0, 0.0, size.0, size.1), turn), size, turn }
    }

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    #[test]
    fn a_turned_picture_is_turned_with_its_outline() {
        let i = painted(&picture(Outline::Rect, 90.0), 20, Some(&two_halves()), false).unwrap();
        assert_eq!(i.dimensions(), (20, 40));
        assert_eq!((i.get_pixel(10, 5).0, i.get_pixel(10, 35).0), (RED, BLUE), "what was left is at the top");
        let i = painted(&picture(Outline::Rect, 30.0), 100, Some(&two_halves()), false).unwrap();
        let (w, h) = write_layout::draw::around((40.0, 20.0), 30.0);
        assert!((i.width() as f32 / i.height() as f32 - w / h).abs() < 0.03);
        assert_eq!(i.get_pixel(0, 0).0[3], 0, "the corners are empty");
    }

    #[test]
    fn a_picture_is_cut_out_flipped_and_cropped() {
        let mut round = picture(Outline::Ellipse, 0.0);
        let i = painted(&round, 80, Some(&two_halves()), false).unwrap();
        assert_eq!((i.get_pixel(1, 1).0[3], i.get_pixel(20, 20).0, i.get_pixel(60, 20).0), (0, RED, BLUE));
        let Ink::Picture(image) = &mut round.what else { panic!() };
        (image.flip.0, image.crop.top) = (true, -1.0);
        let i = painted(&round, 80, Some(&two_halves()), false).unwrap();
        assert_eq!((i.get_pixel(20, 30).0, i.get_pixel(60, 30).0), (BLUE, RED));
        assert_eq!(i.get_pixel(40, 10).0[3], 0, "nothing is above a picture that takes the lower half");
    }

    /// Black lines on nothing are still to be seen on a dark page.
    #[test]
    fn a_picture_on_a_dark_page_lies_on_white() {
        let half = RgbaImage::from_fn(40, 20, |x, _| Rgba(if x < 20 { [0, 0, 0, 255] } else { [0, 0, 0, 0] }));
        let mut bytes = std::io::Cursor::new(vec![]);
        half.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let round = painted(&picture(Outline::Ellipse, 0.0), 80, Some(bytes.get_ref()), true).unwrap();
        let at = |x, y| round.get_pixel(x, y).0;
        assert_eq!((at(20, 20), at(60, 20), at(79, 1)[3]), ([0, 0, 0, 255], [255; 4], 0));
    }

    #[test]
    fn tiles_are_as_large_as_the_picture() {
        let mut all = picture(Outline::Rect, 0.0);
        let Ink::Picture(image) = &mut all.what else { panic!() };
        // At 96 pixels to an inch, 40 pixels are 30 points; so are a quarter of them 7.5.
        image.tiles = Some((0.25, 0.25));
        let i = painted(&all, 400, Some(&two_halves()), false).unwrap();
        let at = |points: f32| i.get_pixel((points * 10.0) as u32, 5).0;
        assert_eq!((at(1.9), at(5.6), at(9.4), at(13.1)), (RED, BLUE, RED, BLUE));
    }

    #[test]
    fn blends_go_from_one_colour_to_the_other() {
        let stop = |at, v| Stop { at, color: Rgb(v, v, v), alpha: 255 };
        let along = |run| Ink::Blend(Arc::new(Blend::new(vec![stop(0, 0), stop(1000, 200)], run, true).unwrap()));
        let shown = |run, turn| painted(&cut(along(run), &Outline::Rect, turn), 40, None, false).unwrap();
        let near = |i: &RgbaImage, x: u32, y: u32, v: u8| {
            let p = i.get_pixel(x, y).0;
            // A pixel is measured in its middle.
            assert!(p[0].abs_diff(v) <= 10 && p[3] == 255, "{p:?} at {x}, {y} instead of {v}");
        };
        let i = shown(Run::Along(0), 0.0);
        near(&i, 0, 10, 0);
        near(&i, 20, 3, 100);
        near(&i, 39, 10, 200);
        let i = shown(Run::Along(0), 180.0);
        near(&i, 39, 10, 0);
        // The last colour is where the corners are.
        let i = shown(Run::Round, 0.0);
        near(&i, 20, 10, 0);
        near(&i, 39, 10, 174);
        let i = shown(Run::Frames(500, 500), 0.0);
        near(&i, 20, 10, 0);
        near(&i, 30, 10, 100);
        near(&i, 20, 15, 100);
        near(&i, 39, 19, 200);
    }

    #[test]
    fn widths_are_a_quarter_apart() {
        assert_eq!(next_width(90.0), next_width(108.0));
        assert!((1.2..1.3).contains(&(next_width(110.0) as f32 / next_width(108.0) as f32)));
        assert!(next_width(400.0) >= 400 && next_width(400.0) <= 500);
        assert_eq!(next_width(1e9), LONGEST);
    }

    #[test]
    fn halved_until_just_large_enough() {
        assert_eq!(level((4000, 3000), 3000.0), 0);
        assert_eq!(level((4000, 3000), 900.0), 2);
        assert_eq!(level((20_000, 100), 20_000.0), 3);
    }
}
