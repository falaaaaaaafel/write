//! Some words as the pages would show them, for dialogs to try a look on before the document gets it.
use crate::Session;
use std::sync::Arc;
use write_doc::{CharChange, ParaChange, Snapshot, model::*};
use write_layout::{Layout, Rect, What};

/// Words with a look, laid out on a page of their own.
pub struct Sample {
    pub layout: Layout,
    pub text: String,
    /// Where the letters are on the page.
    pub rect: Rect,
}

/// The most letters that a sample takes from the document.
const MOST: usize = 44;
/// A width in points in which a sample has one line, however large its letters are.
pub const ONE_LINE: f32 = 100_000.0;
const WORDS: &str = "The tide comes in twice a day";

/// The first words of a text, as many as there is room for.
fn begin(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let Some((end, _)) = text.char_indices().nth(MOST) else { return text };
    text[..end].rsplit_once(' ').map_or(&text[..end], |(words, _)| words).into()
}

impl Session {
    /// Some of the selected words with these changes, in lines of at most this width. The document stays
    /// as it is.
    pub fn sample(&mut self, letters: &[CharChange], paras: &[ParaChange], width: f32) -> Sample {
        let (parts, formats) = (self.parts(), self.layout().formats.clone());
        let first = parts.iter().find(|p| !p.para.is_empty()).or(parts.first());
        let (style, cell) = first.map_or_else(Default::default, |p| (p.style.to_string(), p.cell.clone()));
        let cell = cell.as_deref();
        let chosen = first.map(|p| match self.any_selected() {
            true => p.para.plain_in(p.range.clone()),
            false => self.word_at_caret().map_or(String::new(), |w| p.para.plain_in(w)),
        });
        let text = Some(begin(&chosen.unwrap_or_default())).filter(|t| !t.is_empty()).unwrap_or(WORDS.into());
        // Letters that are hidden could not be judged.
        let shown = letters.iter().filter(|c| !matches!(c, CharChange::Hidden(_)));
        let props =
            shown.fold(self.first_letters().with("vanish", None), |p, c| formats.change_run(&style, cell, &p, c));
        let own = first.map_or_else(Props::default, |p| p.para.props.clone());
        let own = ["numPr", "sectPr", "framePr", "pageBreakBefore"].iter().fold(own, |p, k| p.with(k, None));
        let own = paras.iter().fold(own, |p, c| formats.change_para(&style, cell, &p, c));
        self.sample_of(vec![para_of(own, &[(text, props)])], width)
    }

    /// Paragraphs that are not in the document, in lines of at most this width.
    pub(crate) fn sample_of(&mut self, paras: Vec<Para>, width: f32) -> Sample {
        let text = paras.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join("\n");
        let xml = format!(
            "<w:sectPr><w:pgSz w:w=\"{}\" w:h=\"20000\"/><w:pgMar w:top=\"0\" w:right=\"0\" w:bottom=\"0\" \
             w:left=\"0\" w:header=\"0\" w:footer=\"0\"/></w:sectPr>",
            (width * 20.0) as i32
        );
        let body = &self.snapshot().body().part;
        let section = Block::Section(Raw { id: NodeId::NONE, xml }.into());
        let blocks = paras.into_iter().map(|p| Block::Para(p.into())).chain([section]).collect();
        let story = Story { part: body.clone(), blocks };
        let page = Snapshot { stories: vec![story.into()], ..Snapshot::clone(self.snapshot()) };
        let layout = self.aside(&Arc::new(page));
        let rect = extent(&layout);
        Sample { layout, text, rect }
    }
}

/// A paragraph from pieces of text with their letters.
pub(crate) fn para_of(props: Props, pieces: &[(String, Props)]) -> Para {
    let run = |(text, props): &(String, Props)| Run { len: text.chars().count(), props: props.clone(), obj: None };
    let (text, runs) = (pieces.iter().map(|p| p.0.as_str()).collect(), pieces.iter().map(run).collect());
    Para { id: NodeId::NONE, attrs: String::new(), props, text, runs }
}

/// Where there are letters.
fn extent(layout: &Layout) -> Rect {
    let mut all: Option<Rect> = None;
    for item in layout.pages.first().iter().flat_map(|p| &p.items) {
        let What::Text { para, lines, x, y } = &item.what else { continue };
        for l in &para.lines[lines.clone()] {
            for p in &l.pieces {
                let r = Rect::new(x + p.x, y + l.top, p.width, l.height);
                all = Some(all.map_or(r, |a| a.around(&r)));
            }
        }
    }
    all.unwrap_or_default()
}
