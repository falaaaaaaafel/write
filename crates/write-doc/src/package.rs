//! The zip container of a `.docx`: named parts, their content types and the links between them.
use crate::{
    Error, Result,
    xml::{El, parse_part},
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
}

impl Package {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
            // An OLE container: either an old .doc or a password-protected .docx.
            return Err(Error::NotDocx);
        }
        let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| Error::NotDocx)?;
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

    /// Adds a link and returns its new id. The rest of the relationship part stays as it was.
    pub fn add_rel(&mut self, part: &str, kind: &str, target: &str, external: bool) -> Result<String> {
        let name = rels_name(part);
        let mut root = match self.get(&name) {
            Some(b) => parse_part(b)?.root,
            None => El::new("Relationships").with("xmlns", RELS_NS),
        };
        let taken: Vec<_> = root.els().filter_map(|e| e.attr("Id").map(str::to_string)).collect();
        let id = (1..).map(|i| format!("rId{i}")).find(|id| !taken.contains(id)).expect("numbers do not run out");
        let target = if external { target.to_string() } else { format!("/{target}") };
        let mut rel =
            El::new("Relationship").with("Id", &id).with("Type", format!("{REL_BASE}{kind}")).with("Target", target);
        if external {
            rel.set("TargetMode", "External");
        }
        root = root.child(rel);
        self.set(&name, part_bytes(&root));
        Ok(id)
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
        assert!(matches!(Package::read(&[0xD0, 0xCF, 0x11, 0xE0, 0, 0]), Err(Error::NotDocx)));
    }
}
