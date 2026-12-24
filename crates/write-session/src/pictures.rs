//! Pictures: putting them in the text, taking hold of them, and changing them.
use crate::{Error, Motion, NewPicture, Session, picture_file::natural_size};
use std::sync::Arc;
use write_doc::{
    DrawingChange, Editor, Pos, Selection, Wrapping,
    format::{Align, VAlign},
    model::*,
    picture::{can_change, floating, is_picture},
    xml::El,
};
use write_layout::{Area, Caret, Rect};

/// The picture, chart or shape that is selected.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub at: Pos,
    pub page: usize,
    /// Where it is on the page, before it is turned.
    pub rect: Rect,
    /// Clockwise, in degrees.
    pub turn: f32,
    /// Whether it has a place on the page, and not one in a line of text.
    pub floats: bool,
    /// How the text goes around it, when that is a way Write knows.
    pub wrapping: Option<Wrapping>,
    /// Whether it can be changed. What older versions of Word made can only be moved or deleted.
    pub changeable: bool,
    /// Whether it is one picture, which another can take the place of.
    pub image: bool,
    /// Width and height go together.
    pub keeps_shape: bool,
    pub alt: String,
}

/// A step in front of other floating objects, or behind them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Forward,
    Front,
    Backward,
    Back,
}

/// The sizes a picture can have, in points. Word allows no more than 22 inches.
const SIZES: (f32, f32) = (1.0, 1584.0);
/// How far the arrow keys move a picture, and how far they do with Ctrl.
const STEP: f32 = 7.2;
const PIXEL: f32 = 0.75;

/// Floating drawings with their order.
type Layers = Vec<(Pos, i64)>;

impl Session {
    /// The drawing that is selected, when that is all that is selected.
    pub fn picture(&self) -> Option<Picture> {
        let (from, to) = self.snapshot().ordered(self.selection())?;
        if from.para != to.para || to.at != from.at + 1 {
            return None;
        }
        let obj = self.snapshot().para(from.para)?.run_at(from.at)?.obj.clone()?;
        let shown = self.layout().drawing(from.para, from.at, self.near_page())?;
        let el = obj.el()?;
        let changeable = can_change(&el);
        let on = |e: Option<&El>| e.is_some_and(|l| matches!(l.attr("noChangeAspect"), Some("1" | "true")));
        Some(Picture {
            at: from,
            page: shown.page,
            rect: shown.rect,
            turn: shown.turn,
            floats: shown.anchored,
            wrapping: Wrapping::of(&el),
            changeable,
            image: is_picture(&el),
            keeps_shape: on(el.find("a:graphicFrameLocks")) || on(el.find("a:picLocks")),
            alt: el.find("wp:docPr").and_then(|d| d.attr("descr")).unwrap_or_default().to_string(),
        })
    }

    /// Whether a character is a drawing with a place of its own on the page.
    pub(crate) fn floats(&self, at: Pos) -> bool {
        self.layout().shown(at.para).is_some_and(|b| b.shaped.anchors.iter().any(|a| a.0 as usize == at.at))
    }

    /// A floating picture is not text, so what is typed does not take its place. The caret goes where
    /// it is held.
    pub(crate) fn let_go(&mut self) {
        if let Some(p) = self.picture().filter(|p| p.floats) {
            let at = self.snap(p.at);
            self.stand(at, at, false);
        }
    }

    /// The drawing at a point on a page, in the part of the document that is being written.
    pub fn picture_under(&self, page: usize, x: f32, y: f32) -> Option<Pos> {
        let areas: &[Area] = match self.margin() {
            Some(m) if m.page != page => return None,
            Some(m) if m.footer => &[Area::Footer],
            Some(_) => &[Area::Header],
            None => &[Area::Body, Area::Note],
        };
        let (para, at) = self.layout().drawing_under(page, x, y, areas)?;
        Some(Pos { para, at })
    }

    /// Selects one drawing.
    pub fn take_picture(&mut self, at: Pos) {
        self.settle_typing();
        self.stand(at, Pos { at: at.at + 1, ..at }, false);
    }

    /// The caret goes where the selected drawing is, and nothing is selected any more.
    pub fn leave_picture(&mut self) {
        if let Some(p) = self.picture() {
            let at = Pos { at: p.at.at + usize::from(!p.floats), ..p.at };
            let at = self.snap(at);
            self.settle_typing();
            self.stand(at, at, false);
        }
    }

    /// Puts pictures where the caret is, no larger than there is room for. The last one is selected.
    pub fn insert_pictures(&mut self, new: &[NewPicture]) -> Result<(), Error> {
        if new.is_empty() {
            return Ok(());
        }
        self.end_composing();
        self.let_go();
        self.settle_typing();
        let here = self.selection().head;
        let sizes: Vec<_> = new.iter().map(|n| self.fitting(here, n.size)).collect();
        self.change(|e, at| new.iter().zip(sizes).try_fold(at, |at, (n, size)| e.insert_picture(at, &n.file, size)))?;
        let after = self.selection().head;
        self.take_picture(Pos { at: after.at.saturating_sub(1), ..after });
        Ok(())
    }

    /// A size with the same shape that fits in the column and on the page.
    fn fitting(&self, at: Pos, (w, h): (f32, f32)) -> (f32, f32) {
        let l = self.layout();
        let (Some(o), Some(b)) = (l.origin(at.para, self.near_page()), l.shown(at.para)) else { return (w, h) };
        let across = (o.width - b.format.left.max(0.0) - b.format.right.max(0.0)).max(24.0);
        // A line with a picture is a little higher than the picture.
        let down = (l.pages[o.page].body.h - 6.0).max(24.0);
        let by = (across / w).min(down / h).min(1.0);
        (w * by, h * by)
    }

    /// Changes the selected drawing, which stays selected. Does nothing when it cannot be changed.
    fn change_picture(&mut self, changes: &[DrawingChange]) -> Result<(), Error> {
        match self.picture().filter(|p| p.changeable) {
            Some(p) => self.dress(|e| e.change_drawing(p.at, changes)),
            None => Ok(()),
        }
    }

    /// Puts another picture in the place of the selected one, just as wide.
    pub fn replace_picture(&mut self, new: &NewPicture) -> Result<(), Error> {
        let Some(p) = self.picture().filter(|p| p.changeable && p.image) else { return Ok(()) };
        let (_, high) = self.fitting(p.at, (p.rect.w, p.rect.w * new.size.1 / new.size.0));
        let size = (high * new.size.0 / new.size.1, high);
        let f = new.file.clone();
        self.dress(|e| {
            let link = e.add_image(p.at.para, f.ext, f.content_type, f.data)?;
            let changes =
                [DrawingChange::Image(link.into()), DrawingChange::Whole, DrawingChange::Size(size.0, size.1)];
            e.change_drawing(p.at, &changes)
        })
    }

    /// Gives the selected drawing a width or a height. The other goes along when they belong together.
    pub fn size_picture(&mut self, w: Option<f32>, h: Option<f32>) -> Result<(), Error> {
        let Some(p) = self.picture() else { return Ok(()) };
        let (mut to, now) = ((w.unwrap_or(p.rect.w), h.unwrap_or(p.rect.h)), (p.rect.w.max(0.01), p.rect.h.max(0.01)));
        if p.keeps_shape {
            match (w, h) {
                (Some(w), None) => to.1 = now.1 * w / now.0,
                (None, Some(h)) => to.0 = now.0 * h / now.1,
                _ => {}
            }
        }
        self.change_picture(&[sized(to)])
    }

    /// Makes the selected drawing fill a rectangle on its page. One in a line of text only takes the
    /// size.
    pub fn fit_picture(&mut self, to: Rect) -> Result<(), Error> {
        let Some(p) = self.picture() else { return Ok(()) };
        let mut changes = vec![sized((to.w, to.h))];
        if p.floats && ((to.x - p.rect.x).abs() > 0.01 || (to.y - p.rect.y).abs() > 0.01) {
            changes.extend(self.offset(p.at.para, p.page, to));
        }
        self.change_picture(&changes)
    }

    /// The place of a rectangle as seen from a paragraph on the same page.
    fn offset(&self, para: NodeId, page: usize, to: Rect) -> Option<DrawingChange> {
        let o = self.layout().origin(para, page).filter(|o| o.page == page)?;
        Some(DrawingChange::At(to.x - o.x, to.y - o.y))
    }

    /// The size that the picture's file has, or as much of it as there is room for, with nothing cut
    /// off.
    pub fn reset_picture(&mut self) -> Result<(), Error> {
        let Some(p) = self.picture().filter(|p| p.image) else { return Ok(()) };
        let Some(size) = self.picture_file(p.at).and_then(|b| natural_size(&b)) else { return Ok(()) };
        let size = self.fitting(p.at, size);
        self.change_picture(&[DrawingChange::Whole, sized(size)])
    }

    /// Whether the size in the picture's file is known.
    pub fn can_reset_picture(&self) -> bool {
        self.picture()
            .filter(|p| p.image)
            .and_then(|p| self.picture_file(p.at))
            .is_some_and(|b| natural_size(&b).is_some())
    }

    fn picture_file(&self, at: Pos) -> Option<Arc<[u8]>> {
        let snap = self.snapshot();
        let story = snap.stories.iter().find(|s| s.para(at.para).is_some())?;
        let el = story.para(at.para)?.run_at(at.at)?.obj.as_ref()?.el()?;
        let link = snap.rel(&story.part, el.find("a:blip")?.attr("r:embed")?)?;
        self.doc.package().get(&link.target).cloned()
    }

    /// What the selected drawing shows, for readers who cannot see it.
    pub fn describe_picture(&mut self, text: &str) -> Result<(), Error> {
        self.change_picture(&[DrawingChange::Alt(text.trim().into())])
    }

    /// How the text goes around the selected drawing. One that begins to float stays where it is.
    pub fn wrap_picture(&mut self, to: Wrapping) -> Result<(), Error> {
        let Some(p) = self.picture().filter(|p| p.changeable && p.wrapping != Some(to)) else { return Ok(()) };
        if p.floats || to == Wrapping::Inline {
            return self.change_picture(&[DrawingChange::Wrapping(to)]);
        }
        self.settle_place(&p, p.page, p.rect, &[DrawingChange::Wrapping(to)])
    }

    /// Puts the selected drawing at one of nine places on the page.
    pub fn spot_picture(&mut self, across: Align, down: VAlign) -> Result<(), Error> {
        self.change_picture(&[DrawingChange::Spot(across, down)])
    }

    /// The arrow keys move a floating drawing a little, and with Ctrl even less. Returns whether there
    /// was one to move.
    pub fn nudge_picture(&mut self, motion: Motion) -> Result<bool, Error> {
        let Some(p) = self.picture().filter(|p| p.floats && p.changeable) else { return Ok(false) };
        let (dx, dy) = match motion {
            Motion::Left => (-STEP, 0.0),
            Motion::Right => (STEP, 0.0),
            Motion::Up => (0.0, -STEP),
            Motion::Down => (0.0, STEP),
            Motion::WordLeft => (-PIXEL, 0.0),
            Motion::WordRight => (PIXEL, 0.0),
            Motion::ParaUp => (0.0, -PIXEL),
            Motion::ParaDown => (0.0, PIXEL),
            _ => return Ok(false),
        };
        if let Some(to) = self.offset(p.at.para, p.page, p.rect.moved(dx, dy)) {
            self.change_picture(&[to])?;
        }
        Ok(true)
    }

    /// Where in the text a drawing would go that is dropped at a point on a page.
    pub fn place_under(&self, page: usize, x: f32, y: f32) -> Option<Caret> {
        let (at, end) = self.under(page, x, y)?;
        self.layout().caret(at.para, at.at, end, page)
    }

    /// Drops the selected drawing at a point on a page. `grip` is where it was taken hold of, from its
    /// top left corner. One in a line of text goes to the place in the text at that point.
    pub fn drop_picture(&mut self, page: usize, x: f32, y: f32, grip: (f32, f32)) -> Result<(), Error> {
        let Some(p) = self.picture() else { return Ok(()) };
        if !p.floats {
            let Some((to, _)) = self.under(page, x, y) else { return Ok(()) };
            let stays = to.para == p.at.para && (to.at == p.at.at || to.at == p.at.at + 1);
            if stays || !self.flow(p.at.para).iter().any(|f| f.id == to.para) {
                return Ok(());
            }
            self.near = page;
            return self.dress_near(|e, here| take_along(e, p.at, to, here));
        }
        if !p.changeable || self.layout().pages.get(page).is_none() {
            return Ok(());
        }
        // The other pages have headers of their own, or show the same one.
        let page = if self.margin().is_some() { p.page } else { page };
        self.settle_place(&p, page, Rect { x: x - grip.0, y: y - grip.1, ..p.rect }, &[])
    }

    /// Holds a floating drawing in the paragraph next to its place on the page, and puts it there.
    fn settle_place(&mut self, p: &Picture, page: usize, to: Rect, first: &[DrawingChange]) -> Result<(), Error> {
        let far = |s: &Session| match s.picture() {
            Some(now) if now.page == page => (now.rect.x - to.x).abs() + (now.rect.y - to.y).abs(),
            _ => f32::MAX,
        };
        let mut best: Option<(f32, NodeId, DrawingChange)> = None;
        // The text goes another way around the picture then, which can move the paragraph and the
        // picture with it. So the place is found again until the picture is where it was put.
        for _ in 0..4 {
            let holder = self.holder_near(p.at.para, page, to);
            let Some(place) = self.offset(holder, page, to) else {
                // No paragraph begins on that page, so nothing there can hold it.
                return if first.is_empty() || best.is_some() { Ok(()) } else { self.change_picture(first) };
            };
            self.near = page;
            if best.is_some() {
                self.withdraw()?;
            }
            if !self.hold(p, holder, first, &place)? {
                return Ok(());
            }
            let now = far(self);
            if best.as_ref().is_some_and(|b| b.0 <= now) {
                break;
            }
            best = Some((now, holder, place));
            if now < 0.5 {
                return Ok(());
            }
        }
        // It comes no closer than it was once.
        let Some((_, holder, place)) = best.filter(|b| b.0 < far(self)) else { return Ok(()) };
        self.withdraw()?;
        self.hold(p, holder, first, &place).map(drop)
    }

    /// Takes back the step that was just made, as if it had never been.
    fn withdraw(&mut self) -> Result<(), Error> {
        if let Some(s) = self.doc.withdraw().map_err(Error::Edit)? {
            self.selection = s;
        }
        self.update();
        Ok(())
    }

    /// Changes a drawing and gives it a place that is seen from this paragraph, which holds it then.
    /// Returns whether that made a step to take back.
    fn hold(
        &mut self,
        p: &Picture,
        holder: NodeId,
        first: &[DrawingChange],
        place: &DrawingChange,
    ) -> Result<bool, Error> {
        let was = self.snapshot().clone();
        let changes: Vec<_> = first.iter().chain([place]).cloned().collect();
        self.dress_near(|e, here| {
            e.change_drawing(p.at, &changes)?;
            if holder != p.at.para { take_along(e, p.at, Pos { para: holder, at: 0 }, here) } else { Ok(()) }
        })?;
        Ok(!was.same(self.snapshot()))
    }

    /// The paragraph that begins closest above a place on a page, in the same part of the document.
    /// Text in tables holds no picture from outside.
    fn holder_near(&self, now: NodeId, page: usize, to: Rect) -> NodeId {
        let l = self.layout();
        let middle = to.middle().0;
        let mut best: Option<(f32, NodeId)> = None;
        for p in self.flow(now) {
            let Some(o) = l.origin(p.id, page).filter(|o| o.page == page) else { continue };
            let down = if o.y <= to.y + 1.0 { to.y - o.y } else { (o.y - to.y) * 3.0 };
            let across = (o.x - middle).max(middle - o.x - o.width).max(0.0);
            let far = down.max(0.0) + across * 4.0;
            if best.is_none_or(|(b, _)| far < b) && (p.id == now || self.cell_of(p.id).is_none()) {
                best = Some((far, p.id));
            }
        }
        best.map_or(now, |b| b.1)
    }

    /// Moves the selected drawing in front of others or behind them.
    pub fn layer_picture(&mut self, to: Layer) -> Result<(), Error> {
        let Some((p, mut all, i)) = self.layers() else { return Ok(()) };
        let j = match to {
            Layer::Forward => (i + 1).min(all.len() - 1),
            Layer::Front => all.len() - 1,
            Layer::Backward => i.saturating_sub(1),
            Layer::Back => 0,
        };
        if i == j || !p.changeable {
            return Ok(());
        }
        let own = all.remove(i);
        all.insert(j, own);
        // As few as possible get another number.
        let mut orders: Vec<i64> = all.iter().map(|a| a.1).collect();
        orders.sort_unstable();
        for k in 1..orders.len() {
            orders[k] = orders[k].max(orders[k - 1] + 1);
        }
        self.dress(|e| {
            all.iter()
                .zip(orders)
                .filter(|((_, now), new)| now != new)
                .try_for_each(|((at, _), new)| e.change_drawing(*at, &[DrawingChange::Order(new)]))
        })
    }

    /// The floating drawings on the same side of the text as the selected one, from the furthest to the
    /// closest, and which one is selected.
    fn layers(&self) -> Option<(Picture, Layers, usize)> {
        let p = self.picture().filter(|p| p.floats)?;
        let story = self.snapshot().stories.iter().find(|s| s.para(p.at.para).is_some())?;
        let all = floating(story);
        let side = all.iter().find(|a| a.0 == p.at)?.2;
        let mut all: Layers = all.into_iter().filter(|a| a.2 == side).map(|a| (a.0, a.1)).collect();
        all.sort_by_key(|a| a.1);
        let i = all.iter().position(|a| a.0 == p.at)?;
        Some((p, all, i))
    }

    /// Whether there is something in front of the selected drawing, and something behind it.
    pub fn can_layer(&self) -> (bool, bool) {
        self.layers().map_or((false, false), |(_, all, i)| (i + 1 < all.len(), i > 0))
    }

    /// Deletes from the caret to `to` in the same paragraph. Floating pictures that are held between
    /// stay, because nobody can see that they are there.
    pub(crate) fn erase_beside_pictures(&mut self, to: Pos) -> Option<Vec<(Pos, Pos)>> {
        let here = self.selection().head;
        let (a, z) = (here.at.min(to.at), here.at.max(to.at));
        let held: Vec<usize> = (a..z).filter(|at| self.floats(Pos { at: *at, ..here })).collect();
        if held.is_empty() || here.para != to.para {
            return None;
        }
        let mut parts = Vec::new();
        let mut from = a;
        for h in held.into_iter().chain([z]) {
            if h > from {
                parts.push((Pos { at: from, ..here }, Pos { at: h, ..here }));
            }
            from = h + 1;
        }
        Some(parts)
    }
}

fn sized((w, h): (f32, f32)) -> DrawingChange {
    DrawingChange::Size(w.clamp(SIZES.0, SIZES.1), h.clamp(SIZES.0, SIZES.1))
}

/// Moves a drawing in the text and the selection with it.
fn take_along(e: &mut Editor, from: Pos, to: Pos, here: &mut Selection) -> write_doc::Result<()> {
    let at = e.move_object(from, to)?;
    *here = Selection { anchor: at, head: Pos { at: at.at + 1, ..at } };
    Ok(())
}
