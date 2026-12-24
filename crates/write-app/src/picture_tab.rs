//! The tab for the selected picture, its menus, and choosing picture files.
use crate::{
    act::{Act, Drop},
    amount::Confirmed,
    desk::Source,
    dialog::{Deed, Form},
    field::{Field, Typed},
    kit::{big, boxed, group, small},
    pages::{column, row_of},
    popup::{Item, Pick},
    theme::theme,
    window::Shell,
};
use gpui::{
    AnyElement, AnyView, App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, PathBuilder,
    PathPromptOptions, Pixels, Render, SharedString, Subscription, Window, canvas, div, fill, point, prelude::*, px,
    size,
};
use std::rc::Rc;
use write_doc::{
    Wrapping,
    format::{Align, VAlign},
};
use write_session::{Layer, Session};

/// A small picture of a picture.
fn paint_tile(b: Bounds<Pixels>, faded: bool, w: &mut Window) {
    let (t, k) = (theme(), if faded { 0.45 } else { 1.0 });
    let ground = if faded { t.amber.opacity(0.16) } else { t.surface.blend(t.amber.opacity(0.24)) };
    let line = t.amber.opacity(k);
    w.paint_quad(gpui::quad(b, px(2.5), ground, px(1.2), line, gpui::BorderStyle::Solid));
    let (long, high) = (b.size.width, b.size.height);
    let sun = high * 0.2;
    let at = b.origin + point(long * 0.66, high * 0.2);
    w.paint_quad(fill(Bounds::new(at, size(sun, sun)), line).corner_radii(sun));
    let mut hill = PathBuilder::fill();
    let place = |x: f32, y: f32| b.origin + point(long * x, high * y);
    hill.move_to(place(0.1, 0.86));
    hill.line_to(place(0.38, 0.4));
    hill.line_to(place(0.56, 0.66));
    hill.line_to(place(0.68, 0.54));
    hill.line_to(place(0.9, 0.86));
    hill.close();
    if let Ok(hill) = hill.build() {
        w.paint_path(hill, line);
    }
}

/// Lines of text as bars, with a picture between them.
fn paint_scene(room: Bounds<Pixels>, tile: Bounds<Pixels>, kind: Wrapping, w: &mut Window) {
    const PITCH: f32 = 6.0;
    let (ink, thick, gap) = (theme().accent.opacity(0.42), px(2.2), px(3.0));
    if kind == Wrapping::Behind {
        paint_tile(tile, true, w);
    }
    let around = tile.dilate(gap);
    let mut y = room.top();
    for i in 0.. {
        if y + thick > room.bottom() + px(0.5) {
            break;
        }
        let right = room.left() + room.size.width * [1.0, 0.94, 0.98, 0.9][i % 4];
        let beside = y + thick > around.top() && y < around.bottom();
        let bars = match kind {
            Wrapping::Square if beside => vec![(room.left(), around.left()), (around.right(), right)],
            Wrapping::TopBottom if beside => vec![],
            // The line on which it stands goes on next to its foot.
            Wrapping::Inline if beside && y + px(PITCH) < tile.bottom() => vec![],
            Wrapping::Inline if beside => vec![(room.left(), around.left()), (around.right(), right)],
            _ => vec![(room.left(), right)],
        };
        for (from, to) in bars.into_iter().filter(|(from, to)| *to - *from > px(4.0)) {
            let bar = Bounds::new(point(from, y), size(to - from, thick));
            w.paint_quad(fill(bar, ink).corner_radii(thick / 2.0));
        }
        y += px(PITCH);
    }
    if kind != Wrapping::Behind {
        paint_tile(tile, false, w);
    }
}

fn drawn(wide: f32, high: f32, draw: impl Fn(Bounds<Pixels>, &mut Window) + 'static) -> AnyElement {
    canvas(|_, _, _| (), move |b, (), w, _| draw(b, w)).w(px(wide)).h(px(high)).flex_none().into_any_element()
}

/// Text with a picture that it goes around in one of the ways.
fn wrapped(kind: Wrapping) -> AnyElement {
    drawn(64.0, 46.0, move |b, w| {
        let tile = size(px(24.0), px(18.0));
        let at = match kind {
            Wrapping::Inline => point(b.left() + px(14.0), b.top() + px(8.2)),
            _ => b.center() - point(tile.width / 2.0, tile.height / 2.0),
        };
        paint_scene(b, Bounds::new(at, tile), kind, w);
    })
}

/// A page with a picture at one of nine places.
fn placed(across: Align, down: VAlign) -> AnyElement {
    let page = drawn(60.0, 74.0, move |b, w| {
        let t = theme();
        w.paint_quad(fill(b, t.box_edge).corner_radii(px(3.0)));
        w.paint_quad(fill(b.inset(px(1.0)), t.surface).corner_radii(px(2.0)));
        let room = b.inset(px(8.0));
        let tile = size(px(21.0), px(16.0));
        let free = point(room.size.width - tile.width, room.size.height - tile.height);
        let x = match across {
            Align::Center => 0.5,
            Align::Right => 1.0,
            _ => 0.0,
        };
        let y = match down {
            VAlign::Top => 0.0,
            VAlign::Center => 0.5,
            VAlign::Bottom => 1.0,
        };
        let at = room.origin + point(free.x * x, free.y * y);
        paint_scene(room, Bounds::new(at, tile), Wrapping::Square, w);
    });
    div().size_full().flex().items_center().justify_center().child(page).into_any()
}

fn row(face: AnyElement, name: &'static str, more: &'static str) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(14.0))
        .py(px(4.0))
        .child(face)
        .child(div().flex().flex_col().child(name).child(
            div().text_size(px(12.0)).line_height(px(16.0)).text_color(theme().quiet).whitespace_nowrap().child(more),
        ))
        .into_any_element()
}

const WAYS: [(Wrapping, &str, &str); 5] = [
    (Wrapping::Inline, "In Line with Text", "Moves along with the words, like a letter"),
    (Wrapping::Square, "Square", "Text flows around it"),
    (Wrapping::TopBottom, "Top and Bottom", "Text stays above and below"),
    (Wrapping::Behind, "Behind Text", "Lies under the words"),
    (Wrapping::InFront, "In Front of Text", "Covers the words"),
];

const PLACES: [(VAlign, [&str; 3]); 3] = [
    (VAlign::Top, ["Top Left", "Top Center", "Top Right"]),
    (VAlign::Center, ["Middle Left", "Middle Center", "Middle Right"]),
    (VAlign::Bottom, ["Bottom Left", "Bottom Center", "Bottom Right"]),
];

fn way((kind, name, more): (Wrapping, &'static str, &'static str), now: Option<Wrapping>) -> Item {
    Item::Row(Pick {
        name: name.into(),
        face: Rc::new(move || row(wrapped(kind), name, more)),
        act: Act::Wrap(kind),
        more: None,
        on: now == Some(kind),
    })
}

/// The lists of the tab.
pub(crate) fn picture_items(of: Drop, s: &Session) -> Vec<Item> {
    let Some(p) = s.picture() else { return vec![] };
    if of == Drop::Wrap {
        return WAYS.into_iter().map(|w| way(w, p.wrapping)).collect();
    }
    let body = s.layout().pages[p.page].body;
    let at = |now: f32, len: f32, from: f32, room: f32, part: f32| (from + (room - len) * part - now).abs() < 0.6;
    let sides = [(Align::Left, 0.0), (Align::Center, 0.5), (Align::Right, 1.0)];
    let picks = PLACES.into_iter().zip([0.0, 0.5, 1.0]).flat_map(|((down, names), y)| {
        names.into_iter().zip(sides).map(move |(name, (across, x))| Pick {
            name: name.into(),
            face: Rc::new(move || placed(across, down)),
            act: Act::Spot(across, down),
            more: None,
            on: p.floats && at(p.rect.x, p.rect.w, body.x, body.w, x) && at(p.rect.y, p.rect.h, body.y, body.h, y),
        })
    });
    let grid = Item::Grid(3, (104.0, 90.0), 6.0, picks.collect());
    vec![way(WAYS[0], p.wrapping), Item::Head("With Text Around It"), grid]
}

/// What can be done with the selected picture, at the mouse.
pub(crate) fn picture_menu(s: &Session) -> Vec<Item> {
    let Some(p) = s.picture().filter(|p| p.changeable) else { return vec![] };
    let t = theme();
    let act = |image, name, act, on| Item::act(image, t.amber, name, act, on);
    let mut items = vec![
        act("images-duo", "Change Picture…", Act::ChangePicture, p.image),
        act("arrow-counter-clockwise-duo", "Reset Size", Act::ResetPicture, s.can_reset_picture()),
        act("subtitles-duo", "Alt Text…", Act::AltText, true),
        Item::Line,
    ];
    if p.floats {
        let (front, back) = s.can_layer();
        let layer = |image, name, to, on| Item::act(image, t.violet, name, Act::Layer(to), on);
        items.extend([
            layer("arrow-line-up-duo", "Bring to Front", Layer::Front, front),
            layer("arrow-line-down-duo", "Send to Back", Layer::Back, back),
            Item::Line,
            Item::act("wrap-text-duo", t.violet, "Put in Line with Text", Act::Wrap(Wrapping::Inline), true),
        ]);
    } else {
        let act = Act::Wrap(Wrapping::Square);
        items.push(Item::act("wrap-text-duo", t.violet, "Let Text Flow Around", act, true));
    }
    items
}

impl Shell {
    pub(crate) fn picture_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let now = self.session(cx, |s| s.picture().map(|p| (p.image, s.can_reset_picture(), s.can_layer())));
        let Some((image, sized, (front, back))) = now.flatten() else { return div().into_any_element() };
        let layer = |image, name, to, on| small(image, t.violet, name, Act::Layer(to), on);
        div()
            .id("picture")
            .flex()
            .min_w_0()
            .overflow_x_scroll()
            .child(group(
                "Picture",
                false,
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .child(big("images-duo", t.amber, "Change Picture…", Act::ChangePicture, image))
                    .child(
                        column()
                            .items_start()
                            .child(small(
                                "arrow-counter-clockwise-duo",
                                t.amber,
                                "Reset Size",
                                Act::ResetPicture,
                                sized,
                            ))
                            .child(small("subtitles-duo", t.amber, "Alt Text…", Act::AltText, true)),
                    ),
            ))
            .child(group(
                "Arrange",
                false,
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .child(self.opener("picture-in-picture-duo", t.violet, "Position", Drop::Position))
                    .child(self.opener("wrap-text-duo", t.violet, "Wrap Text", Drop::Wrap))
                    .child(
                        column()
                            .items_start()
                            .child(layer("bring-forward-duo", "Bring Forward", Layer::Forward, front))
                            .child(layer("send-backward-duo", "Send Backward", Layer::Backward, back)),
                    )
                    .child(
                        column()
                            .items_start()
                            .child(layer("arrow-line-up-duo", "Bring to Front", Layer::Front, front))
                            .child(layer("arrow-line-down-duo", "Send to Back", Layer::Back, back)),
                    ),
            ))
            .child(group(
                "Size",
                true,
                column().w(px(176.0)).child(row_of("arrows-vertical-duo", "Height", &self.boxes.height)).child(row_of(
                    "arrows-horizontal-duo",
                    "Width",
                    &self.boxes.width,
                )),
            ))
            .into_any_element()
    }

    /// Lets the user choose files for new pictures, or one that takes the place of the selected picture.
    pub(crate) fn ask_for_pictures(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: !replace,
            prompt: Some(if replace { "Change Picture" } else { "Insert" }.into()),
        });
        cx.spawn_in(window, async move |me, cx| {
            let answer = answer.await;
            let _ = me.update(cx, |me, cx| match answer {
                Ok(Ok(Some(files))) => {
                    if let Some((desk, _)) = &me.desk {
                        desk.update(cx, |d, cx| d.bring(Source::Files(files), replace, cx));
                    }
                }
                Ok(Err(_)) => me.no_chooser(cx),
                _ => {}
            });
        })
        .detach();
    }
}

/// What a picture shows, for readers who cannot see it.
pub struct AltForm {
    text: Entity<Field>,
    _watch: Subscription,
}

impl EventEmitter<Confirmed> for AltForm {}

impl AltForm {
    pub fn new(s: &Session, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let now = s.picture().map(|p| p.alt).unwrap_or_default();
        let text = cx.new(|cx| {
            let mut f = Field::new("Alt text", "For example: volunteers planting eelgrass at low tide", w, cx);
            f.set(&now, cx);
            f
        });
        let watch = cx.subscribe(&text, |_, _, e: &Typed, cx| {
            if matches!(e, Typed::Enter(_)) {
                cx.emit(Confirmed);
            }
        });
        AltForm { text, _watch: watch }
    }
}

impl Focusable for AltForm {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.text.focus_handle(cx)
    }
}

impl Render for AltForm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = "Say what the picture shows and why it is there. Screen readers read this aloud.";
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(div().text_color(theme().quiet).child(hint))
            .child(boxed(self.text.focus_handle(cx).is_focused(w)).child(self.text.clone()))
    }
}

impl Form for Entity<AltForm> {
    fn view(&self) -> AnyView {
        self.clone().into()
    }
    fn size(&self) -> (f32, Option<f32>) {
        (520.0, None)
    }
    fn deed(&self, cx: &App) -> Result<Deed, SharedString> {
        let text = self.read(cx).text.read(cx).text().to_string();
        Ok(Box::new(move |s| s.describe_picture(&text)))
    }
}
