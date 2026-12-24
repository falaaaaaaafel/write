//! How the window itself looks: bright or dark.
use crate::{
    act::Act,
    choices::settings,
    popup::{Item, Pick},
    size::{SIZES, px},
    theme::{Theme, ground, theme_of},
};
use gpui::{AnyElement, App, Bounds, ContentMask, Pixels, Window, canvas, div, fill, point, prelude::*, size};
use std::rc::Rc;
use write_session::Appearance;

const LOOKS: [(&str, Appearance); 3] =
    [("System", Appearance::System), ("Light", Appearance::Light), ("Dark", Appearance::Dark)];

/// What the list holds.
pub(crate) fn appearance_items(cx: &App) -> Vec<Item> {
    let now = settings(cx);
    let pick = |(name, look): (&'static str, Appearance)| Pick {
        name: name.into(),
        act: Act::Appearance(look),
        more: None,
        on: now.appearance == look,
        face: Rc::new(move || face(name, look)),
    };
    // What everything gets in a window with room for it.
    let size = |to: Option<u16>| {
        let name = to.map_or("As in System".into(), |n| format!("{n} Percent"));
        let words = to.map_or("System".into(), |n| format!("{n}%"));
        Pick {
            name: name.into(),
            act: Act::Resize(to),
            more: None,
            on: now.size == to,
            face: Rc::new(move || {
                let middle = div().size_full().flex().items_center().justify_center();
                middle.child(words.clone()).into_any_element()
            }),
        }
    };
    let sizes = [None].into_iter().chain(SIZES.map(Some)).map(size).collect();
    vec![
        Item::Head("Window"),
        Item::Grid(3, (108.0, 94.0), 6.0, LOOKS.map(pick).into()),
        Item::Head("Size of Words and Buttons"),
        Item::Grid(4, (79.0, 34.0), 6.0, sizes),
    ]
}

/// A small window, half bright and half dark when that is up to the desktop.
fn face(name: &'static str, look: Appearance) -> AnyElement {
    let picture = canvas(
        |_, _, _| (),
        move |b, (), w, _| match look {
            Appearance::Light => window(theme_of(false), b, w),
            Appearance::Dark => window(theme_of(true), b, w),
            Appearance::System => {
                let half = size(b.size.width / 2.0, b.size.height);
                for (dark, x) in [(false, px(0.0)), (true, half.width)] {
                    let bounds = Bounds::new(b.origin + point(x, px(0.0)), half);
                    w.with_content_mask(Some(ContentMask { bounds }), |w| window(theme_of(dark), b, w));
                }
            }
        },
    );
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .child(picture.w(px(88.0)).h(px(54.0)))
        .child(name)
        .into_any_element()
}

fn window(t: &Theme, b: Bounds<Pixels>, w: &mut Window) {
    let area =
        |x: f32, y: f32, wide: f32, high: f32| Bounds::new(b.origin + point(px(x), px(y)), size(px(wide), px(high)));
    let mut bar = |r: Bounds<Pixels>, ink, round: f32| w.paint_quad(fill(r, ink).corner_radii(px(round)));
    bar(b, t.box_edge, 8.0);
    w.paint_quad(fill(b.inset(px(1.0)), ground(t.tints[0].ground, t)).corner_radii(px(7.0)));
    let mut bar = |r: Bounds<Pixels>, ink, round: f32| w.paint_quad(fill(r, ink).corner_radii(px(round)));
    bar(area(6.0, 6.0, 76.0, 11.0), t.glass, 4.0);
    for (i, tone) in [t.blue, t.green, t.amber, t.rose].into_iter().enumerate() {
        bar(area(9.0 + 9.0 * i as f32, 8.5, 6.0, 6.0), tone, 2.0);
    }
    bar(area(6.0, 21.0, 18.0, 27.0), t.glass, 4.0);
    for (i, long) in [38.0, 34.0, 38.0, 22.0].into_iter().enumerate() {
        bar(area(32.0, 26.0 + 5.5 * i as f32, long, 2.0), if i == 0 { t.accent } else { t.quiet.opacity(0.6) }, 1.0);
    }
}
