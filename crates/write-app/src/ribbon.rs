//! The tabs of the ribbon and what is on them.
use crate::{
    act::{Act, After, Drop},
    choices::settings,
    keytips::{Part, part},
    kit::{big, group, icon, press, shelf, strong, toggle},
    size::{px, usual},
    spread::Zoom,
    theme::theme,
    window::{Shell, Tab},
};
use gpui::{AnyElement, App, Context, IntoElement, Role, Window, div, prelude::*};
use std::path::Path;
use write_session::session_name;

/// The width that there is for a tab.
pub(crate) fn room(w: &Window) -> f32 {
    let own_frame = matches!(w.window_decorations(), gpui::Decorations::Client { .. });
    usual(w.viewport_size().width) - if own_frame { 48.0 } else { 24.0 }
}

impl Shell {
    pub(crate) fn ribbon(&self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.tab {
            Tab::File => self.file_tab(),
            Tab::Home => self.home_tab(w, cx),
            Tab::Insert => self.insert_tab(cx),
            Tab::Layout => self.layout_tab(cx),
            Tab::Margin => self.margin_tab(cx),
            Tab::TableDesign => self.table_design_tab(w, cx),
            Tab::TableLayout => self.table_layout_tab(w, cx),
            Tab::Picture => self.picture_tab(cx),
            Tab::References => self.references_tab(cx),
            Tab::Review => self.review_tab(),
            Tab::View => self.view_tab(cx),
        };
        let ribbon = div()
            .id("ribbon")
            .role(Role::Toolbar)
            .aria_label("Commands")
            .key_context("Ribbon")
            .px(px(12.0))
            .pt(px(5.0))
            .pb(px(13.0))
            .flex()
            .child(part(Some(Part::Ribbon)))
            .child(content)
            .child(part(None));
        // The keys do not need its buttons, as the ribbon follows the focus.
        self.strip.show(ribbon, ["Commands to the Left", "Commands to the Right"], (5.0, 13.0), None).flex_none()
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
                    .child(big("floppy-disk-back", t.green, "Save As", Act::SaveAs(After::Stay), true))
                    .child(big("file-pdf", t.rose, "Export PDF", Act::Export, self.exporting.is_none())),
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
        // Only a dark window can have dark pages.
        let dark_page = match t.dark {
            true => toggle("moon", t.blue, "Dark Page", Act::DarkPage, settings(cx).dark_page),
            false => big("moon", t.blue, "Dark Page", Act::DarkPage, false),
        };
        shelf()
            .child(group(
                "Show",
                row(div())
                    .child(toggle("sidebar-simple", t.blue, "Navigation Pane", Act::ToggleNav, self.show_nav))
                    .child(toggle("ruler", t.amber, "Ruler", Act::Rulers, settings(cx).rulers))
                    .child(toggle("stack", t.violet, "Structure", Act::Structure, self.show_structure)),
            ))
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
            .child(group(
                "Look",
                row(div()).child(self.opener("circle-half", t.violet, Drop::Appearance)).child(dark_page),
            ))
            .into_any_element()
    }
}
