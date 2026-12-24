//! The tabs of the ribbon and what is on them.
use crate::{
    act::{Act, After},
    kit::{bare, big, group, icon, press, small, strong, toggle},
    spread::Zoom,
    theme::{raised, theme},
    window::{Shell, Tab},
};
use gpui::{AnyElement, App, Context, IntoElement, Role, div, prelude::*, px};
use std::path::Path;
use write_session::session_name;

impl Shell {
    pub(crate) fn ribbon(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let content = match self.tab {
            Tab::File => self.file_tab(),
            Tab::Home => self.home_tab(cx),
            Tab::View => self.view_tab(cx),
        };
        div()
            .id("ribbon")
            .role(Role::Toolbar)
            .flex_none()
            .mx(px(12.0))
            .mb(px(10.0))
            .px(px(4.0))
            .rounded(px(16.0))
            .bg(t.surface)
            .shadow(raised())
            .flex()
            .overflow_hidden()
            .child(content)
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
                .rounded(px(12.0))
                .bg(t.tile)
                .hover(|s| s.bg(t.chosen))
                .active(|s| s.bg(t.press))
                .px(px(12.0))
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(icon("file-doc-duo", 28.0, t.blue))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(strong(div()).truncate().child(name))
                        .child(div().text_size(px(11.0)).text_color(t.faint).truncate().child(folder)),
                )
        });
        div()
            .flex()
            .child(group(
                "Document",
                none,
                div()
                    .flex()
                    .gap(px(2.0))
                    .child(big("file-plus-duo", t.blue, "New", Act::New))
                    .child(big("folder-open-duo", t.amber, "Open", Act::Open))
                    .child(big("floppy-disk-duo", t.green, "Save", Act::Save(After::Stay)))
                    .child(big("floppy-disk-back-duo", t.green, "Save As", Act::SaveAs(After::Stay))),
            ))
            .when(!none, |d| d.child(group("Recent", true, div().flex().gap(px(6.0)).children(cards))))
            .into_any_element()
    }

    fn home_tab(&self, cx: &App) -> AnyElement {
        let t = theme();
        let (undo, redo, some) = self.desk.as_ref().map_or((false, false, false), |(d, _)| {
            let s = d.read(cx).session().borrow();
            (s.can_undo(), s.can_redo(), s.any_selected())
        });
        let column = || div().flex().flex_col().justify_center().gap(px(4.0));
        div()
            .flex()
            .child(group(
                "Undo",
                false,
                column().child(bare("arrow-u-up-left-duo", t.text, "Undo", Act::Undo, undo)).child(bare(
                    "arrow-u-up-right-duo",
                    t.text,
                    "Redo",
                    Act::Redo,
                    redo,
                )),
            ))
            .child(group(
                "Clipboard",
                true,
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(big("clipboard-duo", t.blue, "Paste", Act::Paste))
                    .child(column().child(small("scissors-duo", t.blue, "Cut", Act::Cut, some)).child(small(
                        "copy-duo",
                        t.blue,
                        "Copy",
                        Act::Copy,
                        some,
                    ))),
            ))
            .into_any_element()
    }

    fn view_tab(&self, cx: &App) -> AnyElement {
        let t = theme();
        let desk = self.desk.as_ref().map(|d| d.0.read(cx));
        let zoom = desk.map(|d| (d.zoom(), d.scale()));
        let fit = |z: Zoom| zoom.is_some_and(|(now, _)| now == z);
        let whole = zoom.is_some_and(|(_, s)| (s - 1.0).abs() < 0.001);
        let row = |d: gpui::Div| d.flex().gap(px(2.0));
        row(div())
            .gap(px(0.0))
            .child(group(
                "Show",
                false,
                toggle("sidebar-simple-duo", t.blue, "Navigation Pane", Act::ToggleNav, self.show_nav),
            ))
            .child(group(
                "Zoom",
                false,
                row(div())
                    .child(big("magnifying-glass-minus-duo", t.green, "Zoom Out", Act::ZoomOut))
                    .child(big("magnifying-glass-plus-duo", t.green, "Zoom In", Act::ZoomIn))
                    .child(toggle("file-duo", t.green, "100%", Act::Zoom(Zoom::Free(1.0)), whole)),
            ))
            .child(group(
                "Fit",
                true,
                row(div())
                    .child(toggle("file-duo", t.amber, "One Page", Act::Zoom(Zoom::Page), fit(Zoom::Page)))
                    .child(toggle(
                        "squares-four-duo",
                        t.amber,
                        "Multiple Pages",
                        Act::Zoom(Zoom::Many),
                        fit(Zoom::Many),
                    ))
                    .child(toggle(
                        "arrows-horizontal-duo",
                        t.amber,
                        "Page Width",
                        Act::Zoom(Zoom::Width),
                        fit(Zoom::Width),
                    )),
            ))
            .into_any_element()
    }
}
