//! Icons and fonts that come with Write.
use gpui::{App, AssetSource, SharedString};
use std::{
    borrow::Cow,
    path::{Path, PathBuf},
};

macro_rules! icons {
    ($($name:literal)*) => {
        const ICONS: &[(&str, &[u8])] =
            &[$((concat!($name, ".svg"), include_bytes!(concat!("../../../assets/icons/", $name, ".svg")))),*];
    };
}

icons! {
    "align-center-horizontal-simple" "align-left-simple" "align-right-simple" "anchor-simple" "arrow-bend-down-right" "arrow-down" "arrow-down-right" "arrow-circle-left" "arrow-circle-right" "arrow-counter-clockwise" "arrow-line-down" "arrow-line-up" "arrow-up"
    "arrow-u-up-left" "arrow-u-up-right" "arrows-clockwise" "arrows-down-up" "arrows-in-line-horizontal" "arrows-in-line-vertical"
    "arrows-in-line-horizontal-fill" "arrows-merge" "arrows-out-line-horizontal" "arrows-out-line-horizontal-fill" "arrows-out-line-vertical" "arrows-horizontal"
    "arrows-horizontal-fill" "arrows-vertical" "border-all" "border-all-fill" "border-bottom" "border-inside"
    "border-inside-horizontal" "border-inside-vertical" "border-left" "border-none" "border-outside" "border-right"
    "border-top" "bring-forward" "caret-down" "caret-left" "caret-right" "caret-up" "cell-bottom-center" "cell-bottom-left"
    "cell-bottom-right" "cell-middle-center" "cell-middle-left" "cell-middle-right" "cell-top-center" "cell-top-left"
    "cell-top-right" "check" "check-circle" "circle-half" "circle-half-fill" "clipboard"
    "clipboard-fill" "clipboard-text" "columns" "columns-fill" "columns-plus-left" "columns-plus-right" "copy" "copy-simple" "cursor-click-fill" "dots-three" "eraser" "file" "file-doc"
    "file-fill" "file-pdf" "file-pdf-fill" "file-plus" "file-plus-fill" "file-text-fill" "first-aid-kit" "floppy-disk" "floppy-disk-back"
    "floppy-disk-back-fill" "floppy-disk-fill" "folder-open" "folder-open-fill" "hash" "highlighter"
    "image" "image-fill" "images" "images-fill" "link-simple" "list-bullets" "list-numbers" "magnifying-glass"
    "magnifying-glass-minus" "magnifying-glass-minus-fill" "magnifying-glass-plus"
    "magnifying-glass-plus-fill" "minus" "moon" "moon-fill" "numpad" "page-borders" "page-borders-fill" "page-break" "page-break-fill" "page-footer"
    "page-footer-fill" "page-header" "page-header-fill" "page-margins" "page-margins-fill" "page-number"
    "page-number-fill" "page-size" "page-size-fill" "page-turn" "page-turn-fill" "paint-bucket" "paint-bucket-fill" "paint-brush"
    "paint-brush-fill" "palette" "paint-roller" "paragraph" "pencil-simple" "picture-in-picture" "picture-in-picture-fill"
    "plus" "plus-circle" "push-pin-simple" "rectangle" "rectangle-fill" "repeat" "rows" "rows-plus-bottom" "rows-plus-top" "ruler" "ruler-fill" "scissors" "selection-all" "send-backward" "sidebar-simple"
    "sidebar-simple-fill" "sliders-horizontal" "sliders-horizontal-fill" "sort-ascending" "sort-ascending-fill" "sort-descending" "split-vertical" "square" "square-split-horizontal" "squares-four"
    "squares-four-fill" "stack" "stack-fill" "subtitles" "swap" "table" "table-fill" "text-a-underline" "text-aa" "text-align-center" "text-align-justify" "text-align-left"
    "text-align-right" "text-b" "text-indent" "text-italic" "text-outdent" "text-strikethrough"
    "text-subscript" "text-superscript" "text-underline" "trash" "trash-fill" "tree-structure" "warning-circle" "wrap-text"
    "wrap-text-fill" "x" "x-circle" "x-circle-fill"
    "list-dashes" "list-dashes-fill" "text-h" "text-h-fill" "link" "link-fill" "link-break" "bookmark-simple" "bookmark-simple-fill"
    "article" "article-fill" "arrows-clockwise-fill" "subtitles-fill" "arrow-bend-up-right" "arrow-bend-up-right-fill"
    "arrow-square-out" "globe-simple" "asterisk" "eye" "text-superscript-fill"
    "quotes" "quotes-fill" "books" "books-fill" "plugs-connected" "plugs-connected-fill" "book" "book-open" "newspaper"
    "graduation-cap" "scales" "scales-fill" "file-text" "chats-circle"
    "tag" "tag-fill" "text-columns" "text-columns-fill" "gavel" "gavel-fill" "file-magnifying-glass"
    "text-a-underline-fill" "wave-sine" "wave-sine-fill" "translate" "translate-fill" "book-bookmark" "book-bookmark-fill" "eye-slash"
    "book-open-text-fill" "text-a-marks-fill"
    "skip-forward" "paragraph-ltr" "paragraph-rtl"
}

/// Whether there is an icon with this name.
pub fn has_icon(name: &str) -> bool {
    ICONS.iter().any(|(n, _)| n.strip_suffix(".svg") == Some(name))
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS.iter().find(|(n, _)| *n == path).map(|(_, data)| Cow::Borrowed(*data)))
    }
    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(ICONS.iter().map(|(n, _)| (*n).into()).collect())
    }
}

/// The folder with the fonts that come with Write.
pub fn font_folder() -> PathBuf {
    if let Some(p) = std::env::var_os("WRITE_FONTS") {
        return p.into();
    }
    let program = std::env::current_exe().unwrap_or_default();
    let installed = program.ancestors().nth(2).map(|p| p.join("share/write-app/fonts"));
    // While it is being developed. Where it was built must not be in the program.
    let run_by_cargo = std::env::var_os("CARGO_MANIFEST_DIR").map(|p| Path::new(&p).join("../../assets/fonts"));
    let built = program.ancestors().map(|p| p.join("assets/fonts"));
    installed.into_iter().chain(run_by_cargo).chain(built).find(|p| p.is_dir()).unwrap_or_default()
}

/// The window system runs the hinting of this font wrongly: full stops land up to a pixel too high.
/// It gets a copy without hinting, under a name that an installed version of the font does not have.
const SHAKY: (&str, &str) = ("Carlito", "Carlit-");

/// The name under which the window system knows a font.
pub fn known_as(family: &str) -> &str {
    if family == SHAKY.0 { SHAKY.1 } else { family }
}

fn steady(mut font: Vec<u8>) -> Vec<u8> {
    let number = |d: &[u8], at: usize, len: usize| {
        d.get(at..at + len).map_or(0, |b| b.iter().fold(0usize, |n, b| n << 8 | usize::from(*b)))
    };
    for at in (0..number(&font, 4, 2)).map(|i| 12 + i * 16) {
        let (start, len) = (number(&font, at + 8, 4), number(&font, at + 12, 4));
        match font.get(at..at + 4) {
            // Tables nobody looks for. The order of the names stays right.
            Some(b"fpgm") => font[at..at + 4].copy_from_slice(b"fpgn"),
            Some(b"prep") => font[at..at + 4].copy_from_slice(b"preq"),
            Some(b"name") if start + len <= font.len() => {
                let wide = |s: &str| s.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<_>>();
                let forms = [(wide(SHAKY.0), wide(SHAKY.1)), (SHAKY.0.into(), SHAKY.1.into())];
                for (old, new) in forms {
                    for i in start..(start + len).saturating_sub(old.len() - 1) {
                        if font[i..].starts_with(&old) {
                            font[i..i + new.len()].copy_from_slice(&new);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    font
}

/// Makes the fonts that come with Write known to the window system.
pub fn load_fonts(cx: &App) {
    let files = std::fs::read_dir(font_folder()).into_iter().flatten().flatten().map(|e| e.path());
    let fonts = files.filter(|p| p.extension().is_some_and(|e| e == "ttf")).filter_map(|p| {
        let shaky = p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(SHAKY.0));
        std::fs::read(p).ok().map(|f| if shaky { steady(f) } else { f })
    });
    if let Err(e) = cx.text_system().add_fonts(fonts.map(Cow::Owned).collect()) {
        log::error!("the fonts that come with Write could not be loaded: {e:#}");
    }
}

/// What to tell the user when the fonts that come with Write are not there.
pub(crate) fn font_problem() -> Option<SharedString> {
    let folder = font_folder();
    if folder.join("Carlito-Regular.ttf").is_file() {
        return None;
    }
    log::error!("no fonts in {}", folder.display());
    let text = format!(
        "The fonts that come with Write are missing from {}, so lines and pages can end elsewhere than in \
         Word. Install Write again to bring them back.",
        folder.display()
    );
    Some(text.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use skrifa::{FontRef, MetadataProvider, raw::TableProvider, string::StringId};

    #[test]
    fn a_font_without_its_hinting() {
        let before = std::fs::read(font_folder().join("Carlito-Regular.ttf")).unwrap();
        let after = steady(before.clone());
        let family = |d: &[u8]| {
            let f = FontRef::new(d).unwrap();
            f.localized_strings(StringId::FAMILY_NAME).english_or_first().unwrap().to_string()
        };
        assert_eq!(family(&before), "Carlito");
        assert_eq!(family(&after), known_as("Carlito"));
        let (a, b) = (FontRef::new(&before).unwrap(), FontRef::new(&after).unwrap());
        assert!(a.fpgm().is_ok() && b.fpgm().is_err() && b.data_for_tag(skrifa::Tag::new(b"prep")).is_none());
        assert_eq!(a.charmap().map('g'), b.charmap().map('g'));
    }
}
