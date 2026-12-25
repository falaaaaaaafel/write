//! The zip container of a `.docx`: named parts, their content types and the links between them.
use crate::{
    Error, Result,
    xml::{El, Node, parse_part},
};
use std::{
    collections::HashMap,
    io::{Cursor, Read, Write},
    sync::Arc,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

/// Refuse archives that would unpack to more than this, whatever their size on disk.
const MAX_UNPACKED: u64 = 1 << 30;
const MAX_PARTS: usize = 20_000;

const CONTENT_TYPES: &str = "[Content_Types].xml";
const TYPES_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const RELS_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const REL_BASE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
const STRICT_BASE: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships/";

/// A link from one part to another part or to an outside address.
#[derive(Clone, Debug, PartialEq)]
pub struct Rel {
    pub id: String,
    /// The last segment of the relationship type, for example `image` or `styles`.
    pub kind: String,
    /// The full name of the target part, or the address when `external`.
    pub target: String,
    pub external: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Package {
    /// In archive order, which is kept when saving.
    parts: Vec<(String, Arc<[u8]>)>,
    index: HashMap<String, usize>,
    /// Links added since the file was read, by the part they start at and their id.
    added: Vec<(String, Rel)>,
}

impl Package {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
            // Names inside such a container are written with two bytes for each letter.
            let has = |name: &str| {
                let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
                bytes.windows(wide.len()).any(|w| w == wide)
            };
            let kind = if has("EncryptedPackage") {
                Error::Protected
            } else if has("WordDocument") {
                Error::OldDoc
            } else {
                Error::NotDocx
            };
            return Err(kind);
        }
        let zipped = bytes.starts_with(b"PK");
        let mut zip = ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| if zipped { Error::Zip(e.to_string()) } else { Error::NotDocx })?;
        if zip.len() > MAX_PARTS {
            return Err(Error::TooLarge);
        }
        let (mut package, mut left) = (Package::default(), MAX_UNPACKED);
        for i in 0..zip.len() {
            let file = zip.by_index(i).map_err(|e| Error::Zip(e.to_string()))?;
            if file.is_dir() {
                continue;
            }
            let name = file.name().map_err(|e| Error::Zip(e.to_string()))?.replace('\\', "/");
            let name = name.trim_start_matches('/').to_string();
            let mut data = Vec::new();
            // The declared size can lie, so the limit is enforced while reading.
            file.take(left + 1).read_to_end(&mut data).map_err(|e| Error::Zip(e.to_string()))?;
            left = left.checked_sub(data.len() as u64).ok_or(Error::TooLarge)?;
            package.set(&name, data);
        }
        if package.get(CONTENT_TYPES).is_none() {
            return Err(Error::NotDocx);
        }
        Ok(package)
    }

    pub fn write(&self) -> Result<Vec<u8>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let fail = |e: String| Error::Zip(e);
        for (name, data) in &self.parts {
            // Photos are compressed already; squeezing them again only costs time.
            let packed = matches!(extension(name), "png" | "jpg" | "jpeg" | "gif");
            let method = if packed { CompressionMethod::Stored } else { CompressionMethod::Deflated };
            let options = SimpleFileOptions::default().compression_method(method);
            zip.start_file(name, options).map_err(|e| fail(e.to_string()))?;
            zip.write_all(data).map_err(|e| fail(e.to_string()))?;
        }
        Ok(zip.finish().map_err(|e| fail(e.to_string()))?.into_inner())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().map(|(n, _)| n.as_str())
    }
    /// Part names are compared without regard to case, as the packaging standard requires.
    pub fn get(&self, name: &str) -> Option<&Arc<[u8]>> {
        self.index.get(&name.to_lowercase()).map(|i| &self.parts[*i].1)
    }
    /// The name of a part that holds exactly this.
    pub fn find(&self, data: &[u8]) -> Option<&str> {
        self.parts.iter().find(|(_, d)| **d == *data).map(|(n, _)| n.as_str())
    }
    pub fn set(&mut self, name: &str, data: impl Into<Arc<[u8]>>) {
        let data = data.into();
        match self.index.get(&name.to_lowercase()) {
            Some(i) => self.parts[*i].1 = data,
            None => {
                self.index.insert(name.to_lowercase(), self.parts.len());
                self.parts.push((name.into(), data));
            }
        }
    }

    /// The links that start at `part`. Pass an empty name for the package itself.
    pub fn rels(&self, part: &str) -> Vec<Rel> {
        let Some(Ok(doc)) = self.get(&rels_name(part)).map(|b| parse_part(b)) else { return Vec::new() };
        let folder = part.rsplit_once('/').map_or("", |(f, _)| f);
        doc.root
            .els()
            .filter_map(|e| {
                let external = e.attr("TargetMode") == Some("External");
                let target = e.attr("Target")?;
                Some(Rel {
                    id: e.attr("Id")?.into(),
                    kind: e.attr("Type")?.rsplit('/').next()?.into(),
                    target: if external { target.into() } else { resolve(folder, target) },
                    external,
                })
            })
            .collect()
    }

    pub fn rel_of_kind(&self, part: &str, kind: &str) -> Option<Rel> {
        self.rels(part).into_iter().find(|r| r.kind == kind)
    }

    /// Whether it is of the strict kind, which has names of its own for many things.
    pub(crate) fn is_strict(&self) -> bool {
        self.get(&rels_name("")).is_some_and(|b| b.windows(STRICT_BASE.len()).any(|w| w == STRICT_BASE.as_bytes()))
    }

    /// Adds a link and returns its new id. The rest of the relationship part stays as it was.
    /// A link that is there already is used again.
    pub fn add_rel(&mut self, part: &str, kind: &str, target: &str, external: bool) -> Result<String> {
        let same = |r: &Rel| r.kind == kind && r.target == target && r.external == external;
        if let Some(r) = self.rels(part).into_iter().find(same) {
            return Ok(r.id);
        }
        let name = rels_name(part);
        let mut root = match self.get(&name) {
            Some(b) => parse_part(b)?.root,
            None => El::new("Relationships").with("xmlns", RELS_NS),
        };
        let taken: Vec<_> = root.els().filter_map(|e| e.attr("Id").map(str::to_string)).collect();
        let id = (1..).map(|i| format!("rId{i}")).find(|id| !taken.contains(id)).expect("numbers do not run out");
        let rel = Rel { id: id.clone(), kind: kind.into(), target: target.into(), external };
        self.added.push((part.into(), rel));
        let target = if external { target.to_string() } else { format!("/{target}") };
        let strict = root.els().any(|e| e.attr("Type").is_some_and(|t| t.starts_with(STRICT_BASE)));
        let base = if strict { STRICT_BASE } else { REL_BASE };
        let mut rel =
            El::new("Relationship").with("Id", &id).with("Type", format!("{base}{kind}")).with("Target", target);
        if external {
            rel.set("TargetMode", "External");
        }
        root = root.child(rel);
        self.set(&name, part_bytes(&root));
        Ok(id)
    }

    /// Leaves out pictures, headers and addresses that were added since the file was read and that
    /// nothing shows any more, because adding them was undone.
    pub(crate) fn tidy(&mut self) -> Result<()> {
        for (part, rel) in std::mem::take(&mut self.added) {
            let known = matches!(rel.kind.as_str(), "image" | "header" | "footer" | "hyperlink");
            let id = format!("\"{}\"", rel.id);
            let uses = |b: &Arc<[u8]>| b.windows(id.len()).any(|w| w == id.as_bytes());
            // A header that is not needed takes its own pictures with it.
            if !known || self.get(&part).is_some_and(uses) {
                continue;
            }
            let name = rels_name(&part);
            if let Some(mut root) = self.get(&name).and_then(|b| parse_part(b).ok()).map(|p| p.root) {
                root.kids.retain(|k| !matches!(k, Node::El(e) if e.attr("Id") == Some(&rel.id)));
                self.set(&name, part_bytes(&root));
            }
            if !rel.external && !self.is_linked(&rel.target) {
                let own = [rel.target.clone(), rels_name(&rel.target), format!("/{}", rel.target)];
                self.remove(|n| own.iter().any(|o| o.eq_ignore_ascii_case(n)))?;
            }
        }
        Ok(())
    }

    fn is_linked(&self, name: &str) -> bool {
        let lists: Vec<_> = self.names().filter(|n| n.ends_with(".rels")).collect();
        lists.into_iter().any(|list| {
            // `a/_rels/b.rels` belongs to `a/b`.
            let from = list.replacen("_rels/", "", 1);
            self.rels(from.trim_end_matches(".rels")).iter().any(|r| !r.external && r.target.eq_ignore_ascii_case(name))
        })
    }

    /// Gives a part the links of another one in the same folder.
    pub(crate) fn copy_rels(&mut self, from: &str, to: &str) {
        if let Some(rels) = self.get(&rels_name(from)).cloned() {
            self.set(&rels_name(to), rels);
        }
    }

    /// Adds a part under a free name such as `word/media/image3.png` and declares its type.
    pub fn add_part(&mut self, stem: &str, ext: &str, content_type: &str, data: Vec<u8>) -> Result<String> {
        let name =
            (1..).map(|i| format!("{stem}{i}.{ext}")).find(|n| self.get(n).is_none()).expect("numbers do not run out");
        let mut types = parse_part(self.get(CONTENT_TYPES).ok_or(Error::NotDocx)?)?.root;
        let declared = types.els().any(|e| {
            e.name == "Default"
                && e.attr("Extension").is_some_and(|x| x.eq_ignore_ascii_case(ext))
                && e.attr("ContentType") == Some(content_type)
        });
        if !declared {
            types =
                types.child(El::new("Override").with("PartName", format!("/{name}")).with("ContentType", content_type));
            self.set(CONTENT_TYPES, part_bytes(&types));
        }
        self.set(&name, data);
        Ok(name)
    }

    /// Makes this the kind of file that goes with an extension. Word refuses a file whose content
    /// is of another kind, and macros in one that says it has none.
    pub fn become_kind(&mut self, extension: &str) -> Result<()> {
        let word = "application/vnd.openxmlformats-officedocument.wordprocessingml";
        let macros = "application/vnd.ms-word";
        let want = match extension {
            "docm" => format!("{macros}.document.macroEnabled.main+xml"),
            "dotm" => format!("{macros}.template.macroEnabledTemplate.main+xml"),
            "dotx" => format!("{word}.template.main+xml"),
            _ => format!("{word}.document.main+xml"),
        };
        let main = self.main_part()?;
        if self.content_type(&main).as_ref() != Some(&want) {
            let full = format!("/{main}");
            let mut types = parse_part(self.get(CONTENT_TYPES).ok_or(Error::NotDocx)?)?.root;
            let same = |e: &El| e.attr("PartName").is_some_and(|p| p.eq_ignore_ascii_case(&full));
            types.kids.retain(|k| !matches!(k, Node::El(e) if same(e)));
            types = types.child(El::new("Override").with("PartName", &full).with("ContentType", want));
            self.set(CONTENT_TYPES, part_bytes(&types));
        }
        // A file of this kind has no macros, even if it was given the name of one before.
        if !matches!(extension, "docm" | "dotm") && self.rel_of_kind(&main, "vbaProject").is_some() {
            let name = rels_name(&main);
            let mut root = parse_part(self.get(&name).ok_or(Error::NotDocx)?)?.root;
            root.kids
                .retain(|k| !matches!(k, Node::El(e) if e.attr("Type").is_some_and(|t| t.ends_with("/vbaProject"))));
            self.set(&name, part_bytes(&root));
            self.remove(|n| {
                let name = n.rsplit('/').next().unwrap_or(n).to_lowercase();
                name.starts_with("vbaproject.") || name.starts_with("vbadata.")
            })?;
        }
        Ok(())
    }

    fn remove(&mut self, gone: impl Fn(&str) -> bool) -> Result<()> {
        self.parts.retain(|(n, _)| !gone(n));
        self.index = self.parts.iter().enumerate().map(|(i, (n, _))| (n.to_lowercase(), i)).collect();
        let mut types = parse_part(self.get(CONTENT_TYPES).ok_or(Error::NotDocx)?)?.root;
        types.kids.retain(|k| !matches!(k, Node::El(e) if e.attr("PartName").is_some_and(&gone)));
        self.set(CONTENT_TYPES, part_bytes(&types));
        Ok(())
    }

    fn content_type(&self, name: &str) -> Option<String> {
        let types = parse_part(self.get(CONTENT_TYPES)?).ok()?.root;
        let full = format!("/{name}");
        let own = types.els().find(|e| e.attr("PartName").is_some_and(|p| p.eq_ignore_ascii_case(&full)));
        let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
        let kind = || types.els().find(|e| e.attr("Extension").is_some_and(|x| x.eq_ignore_ascii_case(ext)));
        own.or_else(kind)?.attr("ContentType").map(str::to_string)
    }

    /// Brings a part over from another package, with all that it links to, and returns its name here.
    /// What is here already is used again. `done` remembers what came along before.
    pub fn adopt(&mut self, from: &Package, name: &str, done: &mut HashMap<String, String>) -> Result<String> {
        self.adopt_at(from, name, done, 0)
    }

    fn adopt_at(
        &mut self,
        from: &Package,
        name: &str,
        done: &mut HashMap<String, String>,
        depth: usize,
    ) -> Result<String> {
        if let Some(n) = done.get(name) {
            return Ok(n.clone());
        }
        let data =
            from.get(name).ok_or_else(|| Error::Edit(format!("“{name}” is missing from where it was copied")))?;
        let rels = from.get(&rels_name(name));
        if self.get(name) == Some(data) && self.get(&rels_name(name)) == rels {
            done.insert(name.into(), name.into());
            return Ok(name.into());
        }
        if rels.is_none()
            && let Some((n, _)) = self.parts.iter().find(|(n, d)| d == data && self.get(&rels_name(n)).is_none())
        {
            done.insert(name.into(), n.clone());
            return Ok(n.clone());
        }
        let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "bin"));
        let stem = stem.trim_end_matches(|c: char| c.is_ascii_digit());
        let kind = from.content_type(name).unwrap_or_else(|| "application/octet-stream".into());
        let new = self.add_part(stem, ext, &kind, data.to_vec())?;
        done.insert(name.into(), new.clone());
        if let Some(rels) = rels {
            let mut root = parse_part(rels)?.root;
            let links = from.rels(name);
            // Only addresses are followed by nobody but the user. See `Graft::link`.
            root.kids.retain(|k| {
                !matches!(k, Node::El(e) if links.iter().any(|l| {
                    Some(l.id.as_str()) == e.attr("Id") && if l.external { l.kind != "hyperlink" } else { depth > 64 }
                }))
            });
            for k in &mut root.kids {
                let Node::El(e) = k else { continue };
                let Some(link) = links.iter().find(|l| Some(l.id.as_str()) == e.attr("Id") && !l.external) else {
                    continue;
                };
                // A link to nothing was broken before and may stay so.
                if from.get(&link.target).is_some() {
                    e.set("Target", format!("/{}", self.adopt_at(from, &link.target, done, depth + 1)?));
                }
            }
            self.set(&rels_name(&new), part_bytes(&root));
        }
        Ok(new)
    }

    /// The main document part, found through the package links rather than by its usual name.
    pub fn main_part(&self) -> Result<String> {
        self.rel_of_kind("", "officeDocument").map(|r| r.target).filter(|t| self.get(t).is_some()).ok_or(Error::NotDocx)
    }

    /// A package with only a content type list, ready to receive parts.
    pub(crate) fn empty() -> Self {
        let mut p = Package::default();
        let types = El::new("Types")
            .with("xmlns", TYPES_NS)
            .child(
                El::new("Default")
                    .with("Extension", "rels")
                    .with("ContentType", "application/vnd.openxmlformats-package.relationships+xml"),
            )
            .child(El::new("Default").with("Extension", "xml").with("ContentType", "application/xml"));
        p.set(CONTENT_TYPES, part_bytes(&types));
        p
    }

    /// Adds a part under exactly this name.
    pub(crate) fn add_named(&mut self, name: &str, content_type: &str, data: Vec<u8>) -> Result<()> {
        let types = parse_part(self.get(CONTENT_TYPES).ok_or(Error::NotDocx)?)?.root;
        let types =
            types.child(El::new("Override").with("PartName", format!("/{name}")).with("ContentType", content_type));
        self.set(CONTENT_TYPES, part_bytes(&types));
        self.set(name, data);
        Ok(())
    }
}

pub(crate) fn part_bytes(root: &El) -> Vec<u8> {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
    root.write(&mut s);
    s.into_bytes()
}

pub(crate) fn extension(name: &str) -> &str {
    name.rsplit('/').next().and_then(|f| f.rsplit_once('.')).map_or("", |(_, e)| e)
}

fn rels_name(part: &str) -> String {
    let (folder, file) = part.rsplit_once('/').unwrap_or(("", part));
    if folder.is_empty() { format!("_rels/{file}.rels") } else { format!("{folder}/_rels/{file}.rels") }
}

/// Turns a link target into a part name, relative to the folder that holds the link.
fn resolve(folder: &str, target: &str) -> String {
    let mut path: Vec<&str> =
        if target.starts_with('/') { vec![] } else { folder.split('/').filter(|s| !s.is_empty()).collect() };
    for step in target.split(['/', '\\']) {
        match step {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            s => path.push(s),
        }
    }
    path.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_resolve_inside_the_package() {
        assert_eq!(resolve("word", "media/a.png"), "word/media/a.png");
        assert_eq!(resolve("word", "/word/styles.xml"), "word/styles.xml");
        assert_eq!(resolve("word", "../customXml/item1.xml"), "customXml/item1.xml");
        assert_eq!(resolve("", "../../etc/passwd"), "etc/passwd");
    }

    #[test]
    fn parts_and_links_survive_a_round_trip() {
        let mut p = Package::empty();
        p.add_named("word/document.xml", "application/xml", b"<a/>".to_vec()).unwrap();
        p.add_rel("", "officeDocument", "word/document.xml", false).unwrap();
        let img = p.add_part("word/media/image", "png", "image/png", vec![1, 2, 3]).unwrap();
        let id = p.add_rel("word/document.xml", "image", &img, false).unwrap();
        let q = Package::read(&p.write().unwrap()).unwrap();
        assert_eq!(q.main_part().unwrap(), "word/document.xml");
        let rel = q.rel_of_kind("word/document.xml", "image").unwrap();
        assert_eq!((rel.id, rel.target.as_str()), (id, "word/media/image1.png"));
        assert_eq!(&q.get("WORD/media/IMAGE1.png").unwrap()[..], [1, 2, 3]);
        assert_eq!(p.names().collect::<Vec<_>>(), q.names().collect::<Vec<_>>());
    }

    #[test]
    fn other_files_are_refused() {
        assert!(matches!(Package::read(b"plain text"), Err(Error::NotDocx)));
        let old = |name: &str| {
            let name = name.encode_utf16().flat_map(u16::to_le_bytes);
            Package::read(&[0xD0, 0xCF, 0x11, 0xE0, 0, 0].into_iter().chain(name).collect::<Vec<u8>>())
        };
        assert!(matches!(old("Workbook"), Err(Error::NotDocx)));
        assert!(matches!(old("WordDocument"), Err(Error::OldDoc)));
        assert!(matches!(old("EncryptedPackage"), Err(Error::Protected)));
        assert!(matches!(Package::read(b"PK\x03\x04 and then the download stopped"), Err(Error::Zip(_))));
    }
}
