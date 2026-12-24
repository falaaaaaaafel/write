//! Pictures in the document, decoded in the background at the size they are shown.
use gpui::{App, EntityId, RenderImage, Window};
use image::{Frame, RgbaImage, imageops};
use std::{
    cell::RefCell,
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    rc::{Rc, Weak},
    sync::Arc,
};
use write_doc::format::Edges;
use write_session::{picture_pixels, read_picture};

/// What is done to the pixels before they are drawn. Angles are in tenths of a degree, crops in
/// thousandths, so that equal wishes compare equal.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Bake {
    pub turn: i32,
    pub flip: (bool, bool),
    pub crop: [i32; 4],
}

impl Bake {
    pub fn new(turn: f32, flip: (bool, bool), crop: &Edges<f32>) -> Self {
        let part = |v: f32| (v * 1000.0).round() as i32;
        // Without a turn the crop is done while drawing, which costs no memory.
        let turn = (turn * 10.0).round() as i32 % 3600;
        let crop = if turn == 0 { [0; 4] } else { [crop.top, crop.left, crop.bottom, crop.right].map(part) };
        Bake { turn, flip, crop }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    part: Arc<str>,
    bake: Bake,
    /// How many times it is halved.
    level: u8,
}

enum Slot {
    Loading(Vec<EntityId>),
    Ready { image: Arc<RenderImage>, bytes: usize, used: u64 },
    Bad,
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
    slots: HashMap<Key, Slot>,
    sizes: HashMap<Arc<str>, Option<(u32, u32)>>,
    clock: u64,
    /// What is to be read, and how many are being read.
    waiting: Vec<(Key, Arc<[u8]>)>,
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

    /// The picture in `part` for drawing it `width` device pixels wide. When it is not ready, the
    /// view that is being drawn is told once it is.
    pub fn get(&self, part: &Arc<str>, bake: &Bake, width: f32, window: &mut Window, cx: &mut App) -> Picture {
        let mut inner = self.inner.borrow_mut();
        let size = match inner.sizes.get(part) {
            Some(s) => *s,
            None => {
                let s = (self.files)(part).and_then(|b| picture_pixels(&b));
                inner.sizes.insert(part.clone(), s);
                s
            }
        };
        let Some(size) = size else { return Picture::Bad };
        let level = level(size, width);
        inner.clock += 1;
        let (clock, view) = (inner.clock, window.current_view());
        let key = Key { part: part.clone(), bake: bake.clone(), level };
        match inner.slots.get_mut(&key) {
            Some(Slot::Ready { image, used, .. }) => {
                *used = clock;
                return Picture::Ready(image.clone());
            }
            Some(Slot::Bad) => return Picture::Bad,
            Some(Slot::Loading(views)) => {
                if !views.contains(&view) {
                    views.push(view);
                }
            }
            None => {
                let Some(bytes) = (self.files)(part) else { return Picture::Bad };
                inner.slots.insert(key.clone(), Slot::Loading(vec![view]));
                inner.waiting.push((key.clone(), bytes));
                inner.load(Rc::downgrade(&self.inner), cx);
            }
        }
        // Until then a smaller or larger one will do.
        let other = inner.slots.iter().filter(|(k, _)| k.part == key.part && k.bake == key.bake);
        let ready = other.filter_map(|(k, s)| match s {
            Slot::Ready { image, .. } => Some((k.level.abs_diff(level), image)),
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
            && let Some((key, bytes)) = self.waiting.pop()
        {
            self.busy += 1;
            let (level, bake, me) = (key.level, key.bake.clone(), me.clone());
            let work = cx
                .background_executor()
                .spawn(async move { catch_unwind(AssertUnwindSafe(|| decode(&bytes, level, &bake))).ok().flatten() });
            cx.spawn(async move |cx| {
                let image = work.await;
                cx.update(|cx| {
                    let Some(inner) = me.upgrade() else { return };
                    let mut inner = inner.borrow_mut();
                    inner.busy -= 1;
                    inner.arrived(key, image, cx);
                    inner.load(me, cx);
                });
            })
            .detach();
        }
    }

    fn arrived(&mut self, key: Key, image: Option<RgbaImage>, cx: &mut App) {
        let used = self.clock;
        let slot = image.map_or(Slot::Bad, |i| {
            let bytes = i.as_raw().len();
            Slot::Ready { image: Arc::new(RenderImage::new(vec![Frame::new(i)])), bytes, used }
        });
        if let Some(Slot::Loading(views)) = self.slots.insert(key, slot) {
            views.into_iter().for_each(|v| cx.notify(v));
        }
        for image in self.make_room() {
            cx.drop_image(image, None);
        }
    }

    fn make_room(&mut self) -> Vec<Arc<RenderImage>> {
        let mut ready: Vec<(u64, usize, Key)> = self
            .slots
            .iter()
            .filter_map(|(k, s)| match s {
                Slot::Ready { bytes, used, .. } => Some((*used, *bytes, k.clone())),
                _ => None,
            })
            .collect();
        ready.sort_by_key(|r| std::cmp::Reverse(r.0));
        let mut sum = 0;
        let mut out = Vec::new();
        for (n, (_, bytes, key)) in ready.into_iter().enumerate() {
            sum += bytes;
            // What was drawn just now stays, however large it is.
            if sum > ROOM
                && n > 8
                && let Some(Slot::Ready { image, .. }) = self.slots.remove(&key)
            {
                out.push(image);
            }
        }
        out
    }
}

fn level(size: (u32, u32), width: f32) -> u8 {
    let mut n = 0;
    while n < 12 && (size.0 >> (n + 1)) as f32 >= width.max(1.0) {
        n += 1;
    }
    while size.0.max(size.1) >> n > LONGEST {
        n += 1;
    }
    n
}

/// Reads a picture and turns it into what the window system draws: blue, green, red, alpha.
fn decode(bytes: &[u8], level: u8, bake: &Bake) -> Option<RgbaImage> {
    let mut i = shrink(read_picture(bytes).ok()?.into_rgba8(), 1 << level);
    if bake.flip.0 {
        imageops::flip_horizontal_in_place(&mut i);
    }
    if bake.flip.1 {
        imageops::flip_vertical_in_place(&mut i);
    }
    if bake.turn != 0 {
        i = turned(&cropped(i, bake.crop), bake.turn as f32 / 10.0);
    }
    i.pixels_mut().for_each(|p| p.0.swap(0, 2));
    Some(i)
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

fn cropped(i: RgbaImage, crop: [i32; 4]) -> RgbaImage {
    let (w, h) = i.dimensions();
    let cut = |part: i32, of: u32| (part.clamp(0, 999) as u32 * of) / 1000;
    let [t, l, b, r] = [cut(crop[0], h), cut(crop[1], w), cut(crop[2], h), cut(crop[3], w)];
    let (w2, h2) = (w.saturating_sub(l + r).max(1), h.saturating_sub(t + b).max(1));
    imageops::crop_imm(&i, l.min(w - 1), t.min(h - 1), w2, h2).to_image()
}

/// Turns clockwise about the centre. The result is as large as the turned picture needs.
fn turned(i: &RgbaImage, degrees: f32) -> RgbaImage {
    match degrees.rem_euclid(360.0) {
        90.0 => return imageops::rotate90(i),
        180.0 => return imageops::rotate180(i),
        270.0 => return imageops::rotate270(i),
        _ => {}
    }
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (w, h) = (i.width() as f32, i.height() as f32);
    let (w2, h2) = around((w, h), degrees);
    RgbaImage::from_fn(w2.ceil() as u32, h2.ceil() as u32, |x, y| {
        let (dx, dy) = (x as f32 + 0.5 - w2 / 2.0, y as f32 + 0.5 - h2 / 2.0);
        let (sx, sy) = (dx * cos + dy * sin + w / 2.0 - 0.5, dy * cos - dx * sin + h / 2.0 - 0.5);
        // Blend the four pixels around, with nothing outside the picture.
        let (fx, fy) = (sx.floor(), sy.floor());
        let mut sum = [0.0f32; 4];
        for (ox, oy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let (px, py) = (fx + ox, fy + oy);
            if px < 0.0 || py < 0.0 || px >= w || py >= h {
                continue;
            }
            let part = (1.0 - (sx - px).abs()) * (1.0 - (sy - py).abs());
            let p = i.get_pixel(px as u32, py as u32).0;
            let a = f32::from(p[3]) * part;
            (0..3).for_each(|n| sum[n] += f32::from(p[n]) * a);
            sum[3] += a;
        }
        let c = |n: usize| if sum[3] > 0.0 { (sum[n] / sum[3]).round() as u8 } else { 0 };
        image::Rgba([c(0), c(1), c(2), sum[3].round() as u8])
    })
}

/// The size of the upright box around something that is turned.
pub fn around(size: (f32, f32), degrees: f32) -> (f32, f32) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (sin, cos) = (sin.abs(), cos.abs());
    (size.0 * cos + size.1 * sin, size.0 * sin + size.1 * cos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn shrinking_keeps_colour_at_see_through_edges() {
        let mut i = RgbaImage::from_pixel(4, 4, Rgba([200, 100, 50, 255]));
        i.put_pixel(0, 0, Rgba([0, 0, 0, 0]));
        let s = shrink(i, 2);
        assert_eq!(s.dimensions(), (2, 2));
        assert_eq!(s.get_pixel(1, 1).0, [200, 100, 50, 255]);
        assert_eq!(s.get_pixel(0, 0).0, [200, 100, 50, 191]);
    }

    #[test]
    fn turning() {
        let mut i = RgbaImage::from_pixel(8, 4, Rgba([10, 20, 30, 255]));
        i.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        let q = turned(&i, 90.0);
        assert_eq!(q.dimensions(), (4, 8));
        assert_eq!(q.get_pixel(3, 0).0, [255, 0, 0, 255], "the top left goes to the top right");
        let t = turned(&i, 30.0);
        let (w, h) = around((8.0, 4.0), 30.0);
        assert_eq!(t.dimensions(), (w.ceil() as u32, h.ceil() as u32));
        assert_eq!(t.get_pixel(0, 0).0[3], 0);
        assert_eq!(t.get_pixel(t.width() / 2, t.height() / 2).0, [10, 20, 30, 255]);
    }

    #[test]
    fn halved_until_just_large_enough() {
        assert_eq!(level((4000, 3000), 3000.0), 0);
        assert_eq!(level((4000, 3000), 900.0), 2);
        assert_eq!(level((20_000, 100), 20_000.0), 3);
    }
}
