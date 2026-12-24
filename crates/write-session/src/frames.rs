//! Lines around what is selected, and the colour behind it.
use crate::{Error, Session, format::covers, tables::same};
use write_doc::{
    CharChange, Edge, Line, ParaChange,
    format::{Border, Edges, Merge, Rgb},
    model::IdMap,
    table::{Grid, Reach, TableChange},
    theme::Paint,
};

/// What lines go around.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Framed {
    Letters,
    Paragraphs,
    Cells,
}

/// A line that there is or not, and `None` where there are different ones.
type Seen = Option<Option<Border>>;

/// The lines around something, and the colour behind it.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    /// Each side that there is, with its line.
    sides: Vec<(Edge, Seen)>,
    pub shade: Option<Option<Rgb>>,
}

impl Frame {
    /// Whether there is such a side. One paragraph has nothing inside of it.
    pub fn has(&self, at: Edge) -> bool {
        self.sides.iter().any(|(side, _)| at.has_side(*side))
    }

    /// The line at these sides, when it is the same at all of them.
    pub fn line(&self, at: Edge) -> Option<Option<Border>> {
        same(self.sides.iter().filter(|(side, _)| at.has_side(*side)).map(|s| s.1)).flatten()
    }
}

/// The line itself, however far it is from the text.
fn seen(line: Option<Border>) -> Option<Border> {
    line.map(|b| Border { space: 0.0, ..b })
}

fn around(e: Edges<Seen>) -> Vec<(Edge, Seen)> {
    vec![(Edge::Top, e.top), (Edge::Left, e.left), (Edge::Bottom, e.bottom), (Edge::Right, e.right)]
}

impl Session {
    /// The lines and the colour that there are now around what is selected.
    pub fn frame(&self, what: Framed) -> Frame {
        let look = self.look();
        match what {
            Framed::Letters => {
                let line = look.letter(|f| seen(f.border));
                let sides = around(Edges { top: line, left: line, bottom: line, right: line });
                Frame { sides, shade: look.letter(|f| f.shade) }
            }
            Framed::Paragraphs => {
                let mut sides = around(Edges {
                    top: look.para(|p| seen(p.borders.top)),
                    left: look.para(|p| seen(p.borders.left)),
                    bottom: look.para(|p| seen(p.borders.bottom)),
                    right: look.para(|p| seen(p.borders.right)),
                });
                if self.parts().len() > 1 {
                    sides.push((Edge::InsideH, look.para(|p| seen(p.between))));
                }
                Frame { sides, shade: look.para(|p| p.shade) }
            }
            Framed::Cells => self.frame_of_cells().unwrap_or_default(),
        }
    }

    fn frame_of_cells(&self) -> Option<Frame> {
        let range = self.cells()?;
        let (table, shown) = (self.snapshot().table(range.table)?, self.layout.table(range.table)?);
        let boxes: IdMap<_> = shown.rows.iter().flat_map(|r| &r.cells).map(|c| (c.id, c)).collect();
        let (mut lines, mut shades) = (Vec::new(), Vec::new());
        for (row, c) in Grid::of(table).cells(&range).filter(|(_, c)| c.merge != Merge::Continue) {
            let Some(b) = boxes.get(&c.group.id) else { continue };
            let at = |outer: bool, side, inside| if outer { side } else { inside };
            lines.extend([
                (at(row == range.rows.start, Edge::Top, Edge::InsideH), b.borders.top),
                (at(row + b.rows >= range.rows.end, Edge::Bottom, Edge::InsideH), b.borders.bottom),
                (at(c.columns.start <= range.columns.start, Edge::Left, Edge::InsideV), b.borders.left),
                (at(c.columns.end >= range.columns.end, Edge::Right, Edge::InsideV), b.borders.right),
            ]);
            shades.push(b.shade);
        }
        let all = [Edge::Top, Edge::Left, Edge::Bottom, Edge::Right, Edge::InsideH, Edge::InsideV];
        let there = all.into_iter().filter(|side| lines.iter().any(|l| l.0 == *side));
        let of = |side| same(lines.iter().filter(|l| l.0 == side).map(|l| seen(l.1)));
        Some(Frame { sides: there.map(|side| (side, of(side))).collect(), shade: same(shades) })
    }

    /// What lines and colours are for when nobody says it: some letters, the paragraphs, or the cells when
    /// several are selected or the caret is in one.
    pub fn framed(&self) -> Framed {
        let cells = match self.snapshot().reach(self.selection()) {
            Some(Reach::Cells(_)) => true,
            Some(Reach::Text(..)) => false,
            None => self.cells().is_some(),
        };
        let parts = self.parts();
        match parts.as_slice() {
            _ if cells => Framed::Cells,
            [one] if self.any_selected() && !covers(one) => Framed::Letters,
            _ => Framed::Paragraphs,
        }
    }

    /// Puts lines around what is selected and a colour behind it, or takes them away. Letters only have a
    /// box, so that a line at one side is for their paragraph.
    pub fn surround(
        &mut self,
        what: Framed,
        lines: &[(Edge, Option<Line>)],
        shade: Option<Option<Paint>>,
    ) -> Result<(), Error> {
        let whole = |e: Edge| matches!(e, Edge::All | Edge::Outside);
        match what {
            Framed::Letters if lines.iter().all(|(e, _)| whole(*e)) => {
                let boxes = lines.iter().map(|(_, l)| CharChange::Boxed(*l));
                let all: Vec<_> = boxes.chain(shade.map(CharChange::Shade)).collect();
                self.format_all(&all)
            }
            Framed::Letters | Framed::Paragraphs => {
                let around = lines.iter().map(|(e, l)| ParaChange::Lines(*e, *l));
                let all: Vec<_> = around.chain(shade.map(ParaChange::Shade)).collect();
                self.format_paras(&all)
            }
            Framed::Cells => {
                let around = lines.iter().map(|(e, l)| TableChange::Lines(*e, *l));
                let all: Vec<_> = around.chain(shade.map(TableChange::Shade)).collect();
                let Some(range) = self.cells() else { return Ok(()) };
                self.dress_cells(&range, &all)
            }
        }
    }
}
