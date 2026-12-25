//! Captions of pictures, tables and the like: a label and a number that counts by itself, and some text.
use crate::{
    Chapter, Editor, Moved, Pos, Result, Snapshot,
    code::Code,
    field::{Field, field_items},
    format::Formats,
    model::{NodeId, ObjKind, Para, Props},
    page::CHAPTER_SIGNS,
    refs::{Place, Refs},
    store::Item,
};
use std::ops::Range;

/// How captions with the same label are numbered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptionNumbers {
    /// The name of the format in files.
    pub format: &'static str,
    /// The number of the chapter that is in front, as in 2-1. The numbers begin anew in each one then.
    pub chapter: Option<Chapter>,
}

impl Default for CaptionNumbers {
    fn default() -> Self {
        CaptionNumbers { format: "decimal", chapter: None }
    }
}

/// A new caption.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Caption {
    pub label: String,
    pub numbers: CaptionNumbers,
    /// What comes after the number.
    pub text: String,
    /// Shows its number without the label.
    pub bare: bool,
}

/// A label that captions of a document have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptionKind {
    pub label: String,
    pub numbers: CaptionNumbers,
}

/// What a label is called in fields that count, which take it for one word.
fn word(label: &str) -> String {
    label.split_whitespace().collect::<Vec<_>>().join("_").replace(['"', '“', '”', '\\'], "_")
}

/// The same for telling labels apart. Neither capitals nor what stands for a blank make a difference.
pub(crate) fn key(label: &str) -> String {
    word(label).to_lowercase()
}

/// Whether a field counts captions with a label.
pub(crate) fn counts(code: &Code, label: &str) -> bool {
    code.name == "SEQ" && code.args.len() == 1 && key(&code.args[0]) == key(label)
}

/// The code of a field that counts captions, with other numbers.
fn numbered(mut code: Code, numbers: &CaptionNumbers) -> Code {
    code.set_format(numbers.format);
    code.set('s', numbers.chapter.map(|c| (c.level + 1).to_string()).as_deref());
    code
}

/// The number of a chapter that stands right before a field in its paragraph, and all that belongs to it.
fn chapter_before(p: &Para, fields: &[Field], seq: usize) -> Option<(Range<usize>, Chapter)> {
    let f = fields.iter().rfind(|f| f.name() == "STYLEREF" && f.range.end <= seq)?;
    let code = f.parts();
    let between: String = p.plain_in(f.range.end..seq);
    let sign = Some(between.trim()).filter(|b| b.chars().count() == 1)?.chars().next()?;
    let name = code.arg()?.to_lowercase();
    let level: usize = name.trim_start_matches("heading").trim().parse().ok()?;
    let fits = code.has('s') && CHAPTER_SIGNS.iter().any(|s| s.0 == sign) && (1..=9).contains(&level);
    fits.then(|| (f.range.start..seq, Chapter { level: level - 1, sign }))
}

/// Whether a caption has the chapter that the first one with its label has. One that does not show has none before
/// it.
fn is_usual(p: &Para, fields: &[Field], f: &Field, usual: Option<Chapter>) -> bool {
    let code = f.parts();
    let level = usual.map(|c| (c.level + 1).to_string());
    code.after('s') == level.as_deref()
        && (code.has('h') || chapter_before(p, fields, f.range.start).map(|c| c.1) == usual)
}

fn chapter_code(level: usize) -> String {
    format!("STYLEREF {} \\s", level + 1)
}

/// Where the text of a caption begins that has its number up to a place.
pub(crate) fn text_after(p: &Para, number: usize) -> Option<usize> {
    let between = |c: &char| c.is_whitespace() || ".:;,)-–—".contains(*c);
    p.seen_in(number..p.len()).into_iter().find(|(_, c)| !between(c)).map(|(at, _)| at)
}

/// What stands between the numbers. A line cannot end after a hyphen there.
fn sign(c: char, look: &Props) -> Item {
    match c {
        '-' => Item::object(ObjKind::InRun, "<w:noBreakHyphen/>", look),
        _ => Item::letter(c, look),
    }
}

impl Snapshot {
    /// The labels of the captions in the text, as they first come.
    pub fn caption_kinds(&self) -> Vec<CaptionKind> {
        let mut out: Vec<CaptionKind> = Vec::new();
        for p in self.body().paras().into_iter().filter(|p| p.has_fields()) {
            let fields = p.fields();
            for f in fields.iter().filter(|f| f.name() == "SEQ") {
                let code = f.parts();
                let label = code.arg().unwrap_or_default().replace('_', " ");
                if label.is_empty() || code.has('h') || out.iter().any(|k| key(&k.label) == key(&label)) {
                    continue;
                }
                let chapter = chapter_before(p, &fields, f.range.start).map(|c| c.1);
                let numbers = CaptionNumbers { format: code.format().unwrap_or("decimal"), chapter };
                out.push(CaptionKind { label, numbers });
            }
        }
        out
    }

    /// How the captions with a label are numbered.
    fn caption_numbers(&self, label: &str) -> Option<CaptionNumbers> {
        self.caption_kinds().into_iter().find(|k| key(&k.label) == key(label)).map(|k| k.numbers)
    }

    /// What comes after the number of a new caption. Its text is parted from that as in the last caption with the
    /// same label, unless it begins with a sign of its own.
    fn after_number(&self, c: &Caption) -> String {
        let text = c.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() || text.starts_with(['.', ':', ';', ',', ')']) {
            return text;
        }
        let sign = |p: &&std::sync::Arc<Para>| {
            let f = p.fields().into_iter().find(|f| counts(&f.parts(), &c.label) && !f.parts().has('h'))?;
            Some(p.plain_in(f.range.end..text_after(p, f.range.end)?).trim().to_string())
        };
        let last = self.body().paras().iter().rev().filter(|p| p.has_fields()).find_map(sign).unwrap_or_default();
        let space = if last.is_empty() || last.starts_with(['-', '–', '—']) { " " } else { "" };
        let after = if last.is_empty() { "" } else { " " };
        format!("{space}{last}{after}{text}")
    }
}

impl Refs<'_> {
    /// The label and the number that a new caption gets at a place. `usual` is how those that there are with its
    /// label are numbered.
    fn next_caption(&self, c: &Caption, at: Place, usual: Option<CaptionNumbers>) -> String {
        let own = numbered(Code::read(&format!("SEQ {}", word(&c.label))), &c.numbers);
        let usual = usual.filter(|u| u.chapter != c.numbers.chapter);
        let follows = |n: usize| {
            let (f, usual) = (&self.fields()[n], usual.as_ref()?);
            let p = self.para(f.range.start.para).filter(|_| !f.locked)?;
            let fields = p.fields();
            let f = fields.iter().find(|own| own.range.start == f.range.start.at)?;
            is_usual(p, &fields, f, usual.chapter).then_some(())
        };
        let code = |n: usize, code: &Code| match counts(code, &c.label) && follows(n).is_some() {
            true => numbered(code.clone(), &c.numbers),
            false => code.clone(),
        };
        let number = own.number(self.counted(code, &own, at), "decimal");
        let chapter = c.numbers.chapter.map(|ch| {
            let code = Code::read(&chapter_code(ch.level));
            format!("{}{}", self.chapter(&code, at).unwrap_or_else(|| "0".into()), ch.sign)
        });
        let label = if c.bare { String::new() } else { format!("{} ", c.label.trim()) };
        format!("{label}{}{number}", chapter.unwrap_or_default())
    }
}

impl Snapshot {
    /// All that a caption says that comes beside a paragraph or a table.
    pub fn next_caption(&self, formats: &Formats, c: &Caption, beside: NodeId, above: bool) -> String {
        let refs = Refs::new(self, formats, &|_| None);
        let within = self.table(beside).map_or_else(|| vec![beside], |t| t.paras().iter().map(|p| p.id).collect());
        let place = |id: &NodeId, at: usize| (refs.place(Pos { para: *id, at: 0 }).0, at);
        let at = if above { within.first().map(|p| place(p, 0)) } else { within.last().map(|p| place(p, usize::MAX)) };
        let usual = self.caption_numbers(&c.label);
        refs.next_caption(c, at.unwrap_or_default(), usual) + &self.after_number(c)
    }
}

impl Editor<'_> {
    /// Puts a caption above or below a paragraph or a table, and returns where its text ends. An empty paragraph
    /// becomes the caption. `align` is what its paragraph is told about its place between the margins.
    pub fn insert_caption(&mut self, c: &Caption, beside: NodeId, above: bool, align: Option<&str>) -> Result<Pos> {
        let look = Props::default();
        let shown = look.with("noProof", Some("<w:noProof/>"));
        let plain = |text: &str| -> Vec<Item> { text.chars().map(|c| Item::letter(c, &look)).collect() };
        let mut items = if c.bare { Vec::new() } else { plain(&format!("{} ", c.label.trim())) };
        if let Some(chapter) = c.numbers.chapter {
            items.extend(field_items(&chapter_code(chapter.level), "1", &look, &shown));
            items.push(sign(chapter.sign, &look));
        }
        let code = numbered(Code::read(&format!("SEQ {}", word(&c.label))), &c.numbers);
        items.extend(field_items(&code.to_string(), "1", &look, &shown));
        items.extend(plain(&self.snapshot().after_number(c)));

        let style = self.usual_style("caption")?;
        let own = self.is_para(beside)?.then(|| self.para(beside)).transpose()?;
        let mut props = Props::default().with("pStyle", style.map(|s| format!("<w:pStyle w:val=\"{s}\"/>")).as_deref());
        props = props.with("jc", align);
        if let Some(p) = own.as_ref().filter(|p| p.is_empty()) {
            self.set_props(beside, &props.with("sectPr", p.props.get("sectPr")))?;
            return self.insert_items(Pos { para: beside, at: 0 }, &items);
        }
        // What belongs together stays on one page.
        const KEEP: Option<&str> = Some("<w:keepNext/>");
        if above {
            props = props.with("keepNext", KEEP);
        }
        let Some(new) = self.insert_xml(beside, !above, "<w:p/>")?.pop() else {
            return Err(crate::Error::Edit("there is no place for a caption".into()));
        };
        if let Some(p) = own.filter(|_| !above) {
            // A section that ended with the picture ends with its caption now.
            let end = p.props.get("sectPr");
            props = props.with("sectPr", end);
            self.set_props(beside, &p.props.with("sectPr", None).with("keepNext", KEEP))?;
        }
        self.set_props(new, &props)?;
        self.insert_items(Pos { para: new, at: 0 }, &items)
    }

    /// Numbers the captions with a label in another way. Those that differ from the first one in something, as in an
    /// appendix, keep that.
    pub fn number_captions(&mut self, label: &str, numbers: &CaptionNumbers, moved: &mut Vec<Moved>) -> Result<()> {
        let snap = self.snapshot().clone();
        let Some(usual) = snap.caption_numbers(label).filter(|u| u != numbers) else { return Ok(()) };
        for p in snap.body().paras().into_iter().filter(|p| p.has_fields()) {
            let fields = p.fields();
            // From the end on, so that the places of those before stay the same.
            for f in fields.iter().rev().filter(|f| counts(&f.parts(), label) && !f.locked) {
                let look = p.run_at(f.range.start).map(|r| r.props.clone()).unwrap_or_default();
                let mut code = f.parts();
                let hidden = code.has('h');
                if code.format().unwrap_or(usual.format) == usual.format {
                    code.set_format(numbers.format);
                }
                let follows = numbers.chapter != usual.chapter && is_usual(p, &fields, f, usual.chapter);
                if follows {
                    code.set('s', numbers.chapter.map(|c| (c.level + 1).to_string()).as_deref());
                }
                self.set_code(p.id, f, &code.to_string(), moved)?;
                // One that does not show needs no chapter.
                if hidden || !follows {
                    continue;
                }
                let was = chapter_before(p, &fields, f.range.start).map_or(f.range.start..f.range.start, |c| c.0);
                let mut items = Vec::new();
                if let Some(c) = numbers.chapter {
                    let shown = look.with("noProof", Some("<w:noProof/>"));
                    items.extend(field_items(&chapter_code(c.level), "1", &look, &shown));
                    items.push(sign(c.sign, &look));
                }
                let at = Pos { para: p.id, at: self.delete_in(p.id, was.clone())? };
                self.insert_items(at, &items)?;
                moved.push(Moved::Text { at, old: was.len(), new: items.len() });
            }
        }
        Ok(())
    }

    /// Gives a field in one paragraph another code. One that has another field in its code stays as it is.
    pub(crate) fn set_code(&mut self, id: NodeId, f: &Field, code: &str, moved: &mut Vec<Moved>) -> Result<()> {
        let p = self.para(id)?;
        let pos = |at: usize| Pos { para: id, at };
        let Some(first) = p.run_at(f.range.start) else { return Ok(()) };
        if let Some(o) = first.obj.as_ref().filter(|o| o.name() == "w:fldSimple") {
            let xml = o.el().map(|mut e| {
                e.set("w:instr", format!(" {code} "));
                e.to_string()
            });
            let xml = xml.unwrap_or_default();
            // This stands for the beginning alone, when there is something in it.
            let open = o.kind == ObjKind::Open;
            let xml = if open { xml.trim_end_matches("/>").to_string() + ">" } else { xml };
            return self.replace_object(pos(f.range.start), &xml);
        }
        // Nothing parts the code from what it shows when that is not there yet.
        let sign = |at: &usize| p.run_at(*at).and_then(|r| r.obj.as_ref()).is_some_and(|o| o.name() == "w:fldChar");
        let parted = f.result.start.checked_sub(1).filter(|at| *at > f.range.start).filter(sign);
        let inner = f.range.start + 1..parted.unwrap_or(f.result.start);
        if p.fields().iter().any(|other| inner.contains(&other.range.start)) || inner.is_empty() {
            return Ok(());
        }
        let text = field_items(code, "", &first.props, &first.props).swap_remove(1);
        for at in inner.clone().rev() {
            self.take_object(pos(at))?;
        }
        self.insert_items(pos(inner.start), &[text])?;
        moved.push(Moved::Text { at: pos(inner.start), old: inner.len(), new: 1 });
        Ok(())
    }
}
