//! The tabs of the ribbon and what is on them.
use crate::{
    act::{Act, After},
    keytips::{Part, part},
    kit::{big, group, icon, island, press, shelf, strong, tipped, toggle},
    spread::Zoom,
    theme::{floating, theme},
    window::{Shell, Tab},
};
use gpui::{AnyElement, App, Context, IntoElement, MouseButton, Role, Window, canvas, div, prelude::*, px};
use std::path::Path;
use write_session::session_name;

impl Shell {
    pub(crate) fn ribbon(&self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.tab {
            Tab::File => self.file_tab(),
            Tab::Home => self.home_tab(w, cx),
            Tab::Insert => self.insert_tab(cx),
            Tab::Layout => self.layout_tab(cx),
            Tab::Margin => self.margin_tab(cx),
            Tab::Picture => self.picture_tab(cx),
            Tab::View => self.view_tab(cx),
        };
        let strip = div()
            .id("ribbon")
            .role(Role::Toolbar)
            .aria_label("Commands")
            .key_context("Ribbon")
            .px(px(12.0))
            .pt(px(5.0))
            .pb(px(13.0))
            .flex()
            .overflow_x_scroll()
            .track_scroll(&self.strip)
            .child(part(Some(Part::Ribbon)))
            .child(content)
            .child(part(None));
        // Whether there is more of it is known only once everything has its place.
        let me = cx.entity();
        let look = canvas(
            move |_, _, cx| {
                me.update(cx, |me, cx| {
                    let (at, end) = (me.strip.offset().x, -me.strip.max_offset().x);
                    let more = [at < px(-0.5), at > end + px(0.5)];
                    if me.more != more {
                        me.more = more;
                        let me = cx.entity_id();
                        cx.defer(move |cx| cx.notify(me));
                    }
                })
            },
            |_, _, _, _| (),
        );
        let [left, right] = self.more;
        div()
            .relative()
            .flex_none()
            .child(strip)
            .child(look.absolute().size_0())
            .when(left, |d| d.child(self.further(false, cx)))
            .when(right, |d| d.child(self.further(true, cx)))
    }

    /// The button that scrolls to the part of the ribbon that does not fit. The keys need none, as the
    /// ribbon follows the focus.
    fn further(&self, right: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let (name, image) = match right {
            true => ("Commands to the Right", "caret-right"),
            false => ("Commands to the Left", "caret-left"),
        };
        let button = island(15.0)
            .id(name)
            .role(Role::Button)
            .aria_label(name)
            .debug_selector(|| name.into())
            .size(px(30.0))
            .bg(t.surface)
            .shadow(floating())
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.bg(t.sheet))
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .on_click(cx.listener(move |me, _, _, cx| {
                let far = me.strip.bounds().size.width * 0.7;
                me.scroll_ribbon(if right { -far } else { far }, cx);
            }))
            .child(icon(image, 14.0, t.quiet));
        div()
            .absolute()
            .top(px(5.0))
            .bottom(px(13.0))
            .map(|d| if right { d.right(px(6.0)) } else { d.left(px(6.0)) })
            .flex()
            .items_center()
            .child(tipped(button, name.into()))
    }

    fn file_tab(&self) -> AnyElement {
        let t = theme();
        let files: Vec<_> = self.recent.files().take(6).map(Path::to_path_buf).collect();
        let none = files.is_empty();
        let cards = files.into_iter().enumerate().map(|(i, p)| {
            let folder = p.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
            let name = session_name(&p);
            press(("recent", i), format!("Open {}", p.display()), Act::OpenFile(p), true)
                .w(px(168.0))
                .h(px(72.0))
                .rounded(px(14.0))
                .bg(t.fill)
                .hover(|s| s.bg(t.chosen))
                .active(|s| s.bg(t.press))
                .px(px(12.0))
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(icon("file-doc", 28.0, t.blue))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(strong(div()).truncate().child(name))
                        .child(div().text_size(px(11.0)).text_color(t.faint).truncate().child(folder)),
                )
        });
        shelf()
            .child(group(
                "Document",
                div()
                    .flex()
                    .gap(px(2.0))
                    .child(big("file-plus", t.blue, "New", Act::New, true))
                    .child(big("folder-open", t.amber, "Open", Act::Open, true))
                    .child(big("floppy-disk", t.green, "Save", Act::Save(After::Stay), true))
                    .child(big("floppy-disk-back", t.green, "Save As", Act::SaveAs(After::Stay), true)),
            ))
            .when(!none, |d| d.child(group("Recent", div().flex().gap(px(6.0)).children(cards))))
            .into_any_element()
    }

    fn view_tab(&self, cx: &App) -> AnyElement {
        let t = theme();
        let desk = self.desk.as_ref().map(|d| d.0.read(cx));
        let zoom = desk.map(|d| (d.zoom(), d.scale()));
        let fit = |z: Zoom| zoom.is_some_and(|(now, _)| now == z);
        let whole = zoom.is_some_and(|(_, s)| (s - 1.0).abs() < 0.001);
        let row = |d: gpui::Div| d.flex().gap(px(2.0));
        shelf()
            .child(group("Show", toggle("sidebar-simple", t.blue, "Navigation Pane", Act::ToggleNav, self.show_nav)))
            .child(group(
                "Zoom",
                row(div())
                    .child(big("magnifying-glass-minus", t.green, "Zoom Out", Act::ZoomOut, true))
                    .child(big("magnifying-glass-plus", t.green, "Zoom In", Act::ZoomIn, true))
                    .child(toggle("file", t.green, "100%", Act::Zoom(Zoom::Free(1.0)), whole)),
            ))
            .child(group(
                "Fit",
                row(div())
                    .child(toggle("file", t.amber, "One Page", Act::Zoom(Zoom::Page), fit(Zoom::Page)))
                    .child(toggle("squares-four", t.amber, "Multiple Pages", Act::Zoom(Zoom::Many), fit(Zoom::Many)))
                    .child(toggle(
                        "arrows-horizontal",
                        t.amber,
                        "Page Width",
                        Act::Zoom(Zoom::Width),
                        fit(Zoom::Width),
                    )),
            ))
            .into_any_element()
    }
}
