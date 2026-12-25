//! Pictures and other drawings as the file has them, and the changes that can be made to them.
use crate::{
    Editor, Error, Result,
    edit::Pos,
    format::{Align, VAlign},
    model::{Block, NodeId, OBJECT, Obj, ObjKind, Story},
    store::Item,
    xml::{El, Node, parse_fragment},
};
use std::sync::Arc;

/// How a picture and the text share the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wrapping {
    /// In a line, like a large letter.
    Inline,
    /// The text goes around it.
    Square,
    TopBottom,
    Behind,
    InFront,
}

/// A change to a drawing. Lengths are in points.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawingChange {
    Size(f32, f32),
    Wrapping(Wrapping),
    /// How far a floating one is from the left of its column and the top of its paragraph.
    At(f32, f32),
    /// At one of nine places on the page, by its margins. One in a line begins to float.
    Spot(Align, VAlign),
    /// Higher is closer to the reader.
    Order(i64),
    /// What it shows, in words.
    Alt(Arc<str>),
    /// Another picture file, by the link to it.
    Image(Arc<str>),
    /// Without anything cut off.
    Whole,
}

/// A picture file as it goes into the document.
#[derive(Clone, Debug)]
pub struct PictureFile {
    /// The end of the name, such as `png`.
    pub ext: &'static str,
    pub content_type: &'static str,
    pub data: Vec<u8>,
}

const EMU: f64 = 12_700.0;

/// Points as the file counts them.
fn emu(points: f32) -> i64 {
    (f64::from(points) * EMU).round() as i64
}

/// The order that Word gives to the first floating object of a document.
const FIRST: i64 = 251_658_240;

/// The parts of an anchor in the order the format asks for. Others stay behind those they follow.
const PARTS: [&str; 15] = [
    "wp:simplePos",
    "wp:positionH",
    "wp:positionV",
    "wp:extent",
    "wp:effectExtent",
    "wp:wrapNone",
    "wp:wrapSquare",
    "wp:wrapTight",
    "wp:wrapThrough",
    "wp:wrapTopAndBottom",
    "wp:docPr",
    "wp:cNvGraphicFramePr",
    "a:graphic",
    "wp14:sizeRelH",
    "wp14:sizeRelV",
];

fn is_wrap(name: &str) -> bool {
    name.starts_with("wp:wrap")
}

/// Puts a part in its place, instead of the one that is there.
fn put(e: &mut El, part: El) {
    let rank = |n: &str| PARTS.iter().position(|p| *p == n);
    e.kids.retain(|k| !matches!(k, Node::El(k) if k.name == part.name));
    let own = rank(&part.name);
    let after = |k: &Node| matches!(k, Node::El(k) if rank(&k.name) > own);
    let at = e.kids.iter().position(after).unwrap_or(e.kids.len());
    e.kids.insert(at, Node::El(part));
}

fn drop_parts(e: &mut El, gone: impl Fn(&str) -> bool) {
    e.kids.retain(|k| !matches!(k, Node::El(k) if gone(&k.name)));
}

/// The part of a drawing that tells its place, when Write can change it.
fn holder(e: &El) -> Option<&El> {
    (e.name == "w:drawing").then(|| e.els().find(|k| matches!(k.name.as_str(), "wp:inline" | "wp:anchor"))).flatten()
}

impl Wrapping {
    /// How a drawing goes with the text. `None` when that is a way Write does not offer, or when it is
    /// written in a way that Write cannot change.
    pub fn of(drawing: &El) -> Option<Wrapping> {
        let h = holder(drawing)?;
        if h.name == "wp:inline" {
            return Some(Wrapping::Inline);
        }
        match h.els().find(|k| is_wrap(&k.name))?.name.as_str() {
            "wp:wrapSquare" => Some(Wrapping::Square),
            "wp:wrapTopAndBottom" => Some(Wrapping::TopBottom),
            "wp:wrapNone" if matches!(h.attr("behindDoc"), Some("1" | "true")) => Some(Wrapping::Behind),
            "wp:wrapNone" => Some(Wrapping::InFront),
            _ => None,
        }
    }
}

/// Whether Write can change the size and place of a drawing.
pub fn can_change(drawing: &El) -> bool {
    holder(drawing).is_some()
}

/// Whether a drawing is one picture and nothing else.
pub fn is_picture(drawing: &El) -> bool {
    holder(drawing).and_then(|h| h.path(&["a:graphic", "a:graphicData", "pic:pic"])).is_some()
}

/// A drawing with changes made to it. `order` is for one that begins to float.
fn changed(drawing: &El, changes: &[DrawingChange], order: i64) -> Option<El> {
    holder(drawing)?;
    let mut out = drawing.clone();
    let h = out.els_mut().find(|k| matches!(k.name.as_str(), "wp:inline" | "wp:anchor"))?;
    for c in changes {
        match c {
            DrawingChange::Size(w, high) => resize(h, *w, *high),
            DrawingChange::Wrapping(w) => wrap(h, *w, order),
            DrawingChange::At(x, y) => {
                let to = |name: &str, from: &str, v: f32| {
                    let v = El::new("wp:posOffset").text_child(&emu(v).to_string());
                    El::new(name).with("relativeFrom", from).child(v)
                };
                if h.name == "wp:anchor" {
                    h.set("simplePos", 0);
                    put(h, to("wp:positionH", "column", *x));
                    put(h, to("wp:positionV", "paragraph", *y));
                }
            }
            DrawingChange::Spot(across, down) => {
                if h.name == "wp:inline" {
                    wrap(h, Wrapping::Square, order);
                }
                let to = |name: &str, to: &str| {
                    El::new(name).with("relativeFrom", "margin").child(El::new("wp:align").text_child(to))
                };
                h.set("simplePos", 0);
                put(
                    h,
                    to(
                        "wp:positionH",
                        match across {
                            Align::Center => "center",
                            Align::Right => "right",
                            _ => "left",
                        },
                    ),
                );
                put(
                    h,
                    to(
                        "wp:positionV",
                        match down {
                            VAlign::Top => "top",
                            VAlign::Center => "center",
                            VAlign::Bottom => "bottom",
                        },
                    ),
                );
            }
            DrawingChange::Order(n) => {
                if h.name == "wp:anchor" {
                    h.set("relativeHeight", n);
                }
            }
            DrawingChange::Alt(text) => {
                if let Some(d) = h.get_mut("wp:docPr") {
                    d.unset("title");
                    if text.is_empty() { d.unset("descr") } else { d.set("descr", text) }
                }
            }
            DrawingChange::Image(link) => {
                if let Some(fill) = picture(h).and_then(|p| p.get_mut("pic:blipFill"))
                    && let Some(blip) = fill.get_mut("a:blip")
                {
                    blip.unset("r:link");
                    blip.set("r:embed", link);
                    // A drawing can come along with the picture here, and Word would show that instead.
                    drop_parts(blip, |n| n == "a:extLst");
                }
            }
            DrawingChange::Whole => {
                if let Some(fill) = picture(h).and_then(|p| p.get_mut("pic:blipFill")) {
                    drop_parts(fill, |n| n == "a:srcRect");
                }
            }
        }
    }
    Some(out)
}

fn picture(h: &mut El) -> Option<&mut El> {
    h.get_mut("a:graphic")?.get_mut("a:graphicData")?.get_mut("pic:pic")
}

fn resize(h: &mut El, w: f32, high: f32) {
    let (cx, cy) = (emu(w).max(1), emu(high).max(1));
    put(h, El::new("wp:extent").with("cx", cx).with("cy", cy));
    // A size as a part of the page would win over this one.
    drop_parts(h, |n| n.starts_with("wp14:sizeRel"));
    if let Some(e) = picture(h).and_then(|p| p.get_mut("pic:spPr")?.get_mut("a:xfrm")?.get_mut("a:ext")) {
        e.set("cx", cx);
        e.set("cy", cy);
    }
}

fn wrap(h: &mut El, to: Wrapping, order: i64) {
    if to == Wrapping::Inline {
        h.name = "wp:inline".into();
        for a in ["simplePos", "relativeHeight", "behindDoc", "locked", "layoutInCell", "allowOverlap", "hidden"] {
            h.unset(a);
        }
        for a in ["distT", "distB", "distL", "distR"] {
            h.set(a, 0);
        }
        drop_parts(h, |n| {
            is_wrap(n) || n.starts_with("wp14:sizeRel") || matches!(n, "wp:simplePos" | "wp:positionH" | "wp:positionV")
        });
        return;
    }
    if h.name == "wp:inline" {
        h.name = "wp:anchor".into();
        for (a, v) in [("distT", 0), ("distB", 0), ("distL", 114_300), ("distR", 114_300), ("simplePos", 0)] {
            h.set(a, v);
        }
        h.set("relativeHeight", order);
        for (a, v) in [("behindDoc", 0), ("locked", 0), ("layoutInCell", 1), ("allowOverlap", 1)] {
            h.set(a, v);
        }
        put(h, El::new("wp:simplePos").with("x", 0).with("y", 0));
        for (name, from) in [("wp:positionH", "column"), ("wp:positionV", "paragraph")] {
            put(h, El::new(name).with("relativeFrom", from).child(El::new("wp:posOffset").text_child("0")));
        }
    }
    drop_parts(h, is_wrap);
    h.set("behindDoc", u8::from(to == Wrapping::Behind));
    put(
        h,
        match to {
            Wrapping::Square => El::new("wp:wrapSquare").with("wrapText", "bothSides"),
            Wrapping::TopBottom => El::new("wp:wrapTopAndBottom"),
            _ => El::new("wp:wrapNone"),
        },
    );
}

/// All drawings of a story that float, with their order and whether they are behind the text.
pub fn floating(story: &Story) -> Vec<(Pos, i64, bool)> {
    let mut out = Vec::new();
    for p in story.paras() {
        for (at, r) in p.spans() {
            let Some(o) = r.obj.as_ref().filter(|o| o.name() == "w:drawing" && o.xml.contains("<wp:anchor")) else {
                continue;
            };
            let Some(e) = o.el() else { continue };
            let Some(h) = holder(&e).filter(|h| h.name == "wp:anchor") else { continue };
            let order = h.attr("relativeHeight").and_then(|n| n.parse().ok()).unwrap_or(0);
            out.push((Pos { para: p.id, at }, order, matches!(h.attr("behindDoc"), Some("1" | "true"))));
        }
    }
    out
}

/// A number for a drawing that no other one in these blocks has.
fn free_number(blocks: &[Block], least: i64) -> i64 {
    fn look(blocks: &[Block], most: &mut i64) {
        for b in blocks {
            b.each_para(&mut |p| {
                for o in p.runs.iter().filter_map(|r| r.obj.as_ref()) {
                    for (i, _) in o.xml.match_indices("<wp:docPr ") {
                        let tag = o.xml[i..].split('>').next().unwrap_or_default();
                        let id = tag.split(" id=\"").nth(1).and_then(|r| r.split('"').next()?.parse().ok());
                        *most = (*most).max(id.unwrap_or(0));
                    }
                }
            });
        }
    }
    let mut most = least - 1;
    look(blocks, &mut most);
    most + 1
}

impl Editor<'_> {
    fn drawing(&self, at: Pos) -> Result<El> {
        let p = self.para(at.para)?;
        let obj = p
            .run_at(at.at)
            .and_then(|r| r.obj.as_ref())
            .ok_or_else(|| Error::Edit("there is no picture here".into()))?;
        parse_fragment(&obj.xml)
    }

    fn story_of(&self, id: NodeId) -> Option<Arc<Story>> {
        self.snapshot().stories.iter().find(|s| s.para(id).is_some()).cloned()
    }

    /// Puts a picture in the text, `size` points large. Returns the place after it.
    pub fn insert_picture(&mut self, at: Pos, file: &PictureFile, size: (f32, f32)) -> Result<Pos> {
        let link = self.add_image(at.para, file.ext, file.content_type, file.data.clone())?;
        let id = self.snapshot().stories.iter().map(|s| free_number(&s.blocks, 1)).max().unwrap_or(1);
        let (cx, cy) = (emu(size.0).max(1), emu(size.1).max(1));
        let strict = self.is_strict(at.para);
        let kind = if strict { "http://purl.oclc.org/ooxml/drawingml/picture" } else { PICTURE };
        let el = El::new;
        let xfrm =
            el("a:xfrm").child(el("a:off").with("x", 0).with("y", 0)).child(el("a:ext").with("cx", cx).with("cy", cy));
        let pic = el("pic:pic")
            .child(
                el("pic:nvPicPr")
                    .child(el("pic:cNvPr").with("id", id).with("name", format!("Picture {id}")))
                    .child(el("pic:cNvPicPr")),
            )
            .child(
                el("pic:blipFill")
                    .child(el("a:blip").with("r:embed", link))
                    .child(el("a:stretch").child(el("a:fillRect"))),
            )
            .child(el("pic:spPr").child(xfrm).child(el("a:prstGeom").with("prst", "rect").child(el("a:avLst"))));
        let inline = ["distT", "distB", "distL", "distR"]
            .iter()
            .fold(el("wp:inline"), |e, a| e.with(a, 0))
            .child(el("wp:extent").with("cx", cx).with("cy", cy))
            .child(el("wp:effectExtent").with("l", 0).with("t", 0).with("r", 0).with("b", 0))
            .child(el("wp:docPr").with("id", id).with("name", format!("Picture {id}")))
            .child(el("wp:cNvGraphicFramePr").child(el("a:graphicFrameLocks").with("noChangeAspect", 1)))
            .child(el("a:graphic").child(el("a:graphicData").with("uri", kind).child(pic)));
        self.insert_object(at, ObjKind::InRun, &el("w:drawing").child(inline).to_string())
    }

    /// Changes the drawing at a place. One that Write cannot change stays as it is.
    pub fn change_drawing(&mut self, at: Pos, changes: &[DrawingChange]) -> Result<()> {
        let now = self.drawing(at)?;
        let story = self.story_of(at.para);
        let order = story.map_or(FIRST, |s| floating(&s).iter().map(|f| f.1 + 1024).fold(FIRST, i64::max));
        match changed(&now, changes, order) {
            Some(new) if new != now => self.replace_object(at, &new.to_string()),
            _ => Ok(()),
        }
    }

    /// Takes an object to another place in the same story, and returns that place.
    pub fn move_object(&mut self, from: Pos, to: Pos) -> Result<Pos> {
        let p = self.para(from.para)?;
        let run = p.run_at(from.at).ok_or_else(|| Error::Edit("there is no picture here".into()))?;
        let Some(obj) = run.obj.clone() else { return Err(Error::Edit("there is no picture here".into())) };
        let item = Item { ch: OBJECT, props: run.props.clone(), obj: Some(Obj { ..obj }) };
        self.insert_items(to, &[item])?;
        let same = to.para == from.para;
        let from = Pos { at: from.at + usize::from(same && to.at <= from.at), ..from };
        // A link that had nothing else in it goes too.
        let long = self.para(from.para)?.len();
        self.delete(from, Pos { at: from.at + 1, ..from })?;
        let gone = if same && from.at < to.at { long - self.para(from.para)?.len() } else { 0 };
        Ok(Pos { at: to.at - gone, ..to })
    }
}

const PICTURE: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";

#[cfg(test)]
mod tests {
    use super::*;

    const INLINE: &str = "<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\" wp14:anchorId=\"7\"><wp:extent cx=\"100\" cy=\"200\"/><wp:docPr id=\"4\" name=\"P\"/><a:graphic><a:graphicData uri=\"x\"><c:chart r:id=\"rId9\"/></a:graphicData></a:graphic></wp:inline></w:drawing>";

    fn after(xml: &str, changes: &[DrawingChange]) -> String {
        changed(&parse_fragment(xml).unwrap(), changes, 7).unwrap().to_string()
    }

    #[test]
    fn there_and_back_leaves_no_trace() {
        for w in [Wrapping::Square, Wrapping::TopBottom, Wrapping::Behind, Wrapping::InFront] {
            let there = after(INLINE, &[DrawingChange::Wrapping(w)]);
            assert_eq!(Wrapping::of(&parse_fragment(&there).unwrap()), Some(w));
            assert_eq!(after(&there, &[DrawingChange::Wrapping(Wrapping::Inline)]), INLINE, "{there}");
        }
    }

    #[test]
    fn parts_stand_in_their_order() {
        let spot = DrawingChange::Spot(Align::Right, VAlign::Bottom);
        let xml = after(INLINE, &[spot, DrawingChange::Size(10.0, 20.0), DrawingChange::Alt("A chart".into())]);
        assert_eq!(
            xml,
            "<w:drawing><wp:anchor distT=\"0\" distB=\"0\" distL=\"114300\" distR=\"114300\" wp14:anchorId=\"7\" simplePos=\"0\" relativeHeight=\"7\" behindDoc=\"0\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"1\"><wp:simplePos x=\"0\" y=\"0\"/><wp:positionH relativeFrom=\"margin\"><wp:align>right</wp:align></wp:positionH><wp:positionV relativeFrom=\"margin\"><wp:align>bottom</wp:align></wp:positionV><wp:extent cx=\"127000\" cy=\"254000\"/><wp:wrapSquare wrapText=\"bothSides\"/><wp:docPr id=\"4\" name=\"P\" descr=\"A chart\"/><a:graphic><a:graphicData uri=\"x\"><c:chart r:id=\"rId9\"/></a:graphicData></a:graphic></wp:anchor></w:drawing>"
        );
        let moved = after(&xml, &[DrawingChange::At(10.0, -5.0), DrawingChange::Order(9)]);
        assert!(moved.contains("relativeFrom=\"column\"><wp:posOffset>127000</wp:posOffset>"));
        assert!(moved.contains("relativeFrom=\"paragraph\"><wp:posOffset>-63500</wp:posOffset>"));
        assert!(moved.contains("relativeHeight=\"9\"") && !moved.contains("wp:align"));
    }

    #[test]
    fn what_write_does_not_know_stays() {
        let old = "<w:pict><v:shape/></w:pict>";
        assert!(changed(&parse_fragment(old).unwrap(), &[DrawingChange::Size(1.0, 1.0)], 1).is_none());
        let tight = after(INLINE, &[DrawingChange::Wrapping(Wrapping::Square)])
            .replace("<wp:wrapSquare wrapText=\"bothSides\"/>", "<wp:wrapTight wrapText=\"left\"/>");
        assert_eq!(Wrapping::of(&parse_fragment(&tight).unwrap()), None);
        assert!(after(&tight, &[DrawingChange::At(1.0, 1.0)]).contains("<wp:wrapTight wrapText=\"left\"/>"));
    }
}
