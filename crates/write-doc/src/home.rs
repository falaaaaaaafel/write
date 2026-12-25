//! Where a package has the parts that are edited as lists of definitions, and how one begins that is not there yet.
use crate::{
    Document, Result,
    package::{Package, Rel, part_bytes},
    xml::{El, namespace, parse_fragment},
};

/// The part with what programs and the user keep about a document, by name.
pub(crate) const PROPERTIES: &str = "properties";
/// The part with the sources that Write keeps with a document.
pub(crate) const SOURCES: &str = "sources";

/// Marks the part with sources as that of Write.
const SOURCES_NS: &str = "urn:x-write:sources";
const PROPS_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/customXml";
const PROPS_TYPE: &str = "application/vnd.openxmlformats-officedocument.customXmlProperties+xml";
const PROPERTIES_TYPE: &str = "application/vnd.openxmlformats-officedocument.custom-properties+xml";

/// The namespaces of properties and of their values.
pub(crate) fn property_names(strict: bool) -> [&'static str; 2] {
    match strict {
        true => [
            "http://purl.oclc.org/ooxml/officeDocument/customProperties",
            "http://purl.oclc.org/ooxml/officeDocument/docPropsVTypes",
        ],
        false => [
            "http://schemas.openxmlformats.org/officeDocument/2006/custom-properties",
            "http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes",
        ],
    }
}

/// The names that links to the properties have in files of the usual kind and in strict ones.
const PROPERTIES_LINKS: [&str; 2] = ["custom-properties", "customProperties"];

/// The name of the part of a kind, or the one that it would get. `links` are those of the text.
pub(crate) fn part(package: &Package, kind: &str, links: &[Rel]) -> Result<String> {
    let target = |r: Rel| r.target;
    Ok(match kind {
        PROPERTIES => {
            let found = PROPERTIES_LINKS.iter().find_map(|k| package.rel_of_kind("", k)).map(target);
            found.unwrap_or_else(|| "docProps/custom.xml".into())
        }
        SOURCES => {
            let ours = |r: &&Rel| {
                let has = |b: &[u8]| b.windows(SOURCES_NS.len()).any(|w| w == SOURCES_NS.as_bytes());
                r.kind == "customXml" && !r.external && package.get(&r.target).is_some_and(|b| has(b))
            };
            let free = || (1..).map(|n| format!("customXml/item{n}.xml")).find(|n| package.get(n).is_none());
            links.iter().find(ours).cloned().map(target).or_else(free).expect("numbers do not run out")
        }
        _ => {
            let main = package.main_part()?;
            let folder = main.rsplit_once('/').map_or(String::new(), |(f, _)| format!("{f}/"));
            let found = links.iter().find(|r| r.kind == kind).cloned().map(target);
            found.unwrap_or_else(|| format!("{folder}{kind}.xml"))
        }
    })
}

/// A part of a kind with nothing in it.
pub(crate) fn root(kind: &str, strict: bool) -> El {
    match kind {
        PROPERTIES => {
            let [own, values] = property_names(strict);
            El::new("Properties").with("xmlns", own).with("xmlns:vt", values)
        }
        SOURCES => El::new("sources").with("xmlns", SOURCES_NS),
        _ => El::new(&format!("w:{kind}")).with("xmlns:w", namespace("w").expect("w is one of our prefixes")),
    }
}

/// Makes room for a part that is not there yet, and links to it from where it belongs. `main` is the text.
pub(crate) fn add(package: &mut Package, kind: &str, main: &str, part: &str) -> Result<()> {
    match kind {
        PROPERTIES => {
            package.add_named(part, PROPERTIES_TYPE, Vec::new())?;
            package.add_rel("", PROPERTIES_LINKS[usize::from(package.is_strict())], part, false)?;
        }
        SOURCES => {
            package.add_named(part, "application/xml", Vec::new())?;
            package.add_rel(main, "customXml", part, false)?;
            // Word tells such parts apart by an id of their own.
            let about = El::new("ds:datastoreItem")
                .with("ds:itemID", "{6B1D3E0C-5C1B-4E57-9D3A-0F2C7A9E4B61}")
                .with("xmlns:ds", PROPS_NS)
                .child(El::new("ds:schemaRefs").child(El::new("ds:schemaRef").with("ds:uri", SOURCES_NS)));
            let about = package.add_part("customXml/itemProps", "xml", PROPS_TYPE, part_bytes(&about))?;
            package.add_rel(part, "customXmlProps", &about, false)?;
        }
        _ => {
            let content_type = format!("application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml");
            package.add_named(part, &content_type, Vec::new())?;
            package.add_rel(main, kind, part, false)?;
        }
    }
    Ok(())
}

impl Document {
    /// Keeps a text about the document under a name.
    pub(crate) fn set_property(&mut self, name: &str, text: &str) -> Result<()> {
        let key = format!("property:{name}");
        let read = |xml: &String| parse_fragment(xml).ok()?.attr("pid")?.parse::<u32>().ok();
        let known = self.entry(PROPERTIES, &key);
        // The first number for one is 2.
        let new = || self.entries(PROPERTIES).iter().filter_map(read).max().unwrap_or(1).max(1).saturating_add(1);
        let pid = known.as_ref().and_then(read).unwrap_or_else(new);
        let [own, values] = property_names(self.package().is_strict());
        let property = El::new("property")
            .with("xmlns", own)
            .with("fmtid", "{D5CDD505-2E9C-101B-9397-08002B2CF9AE}")
            .with("pid", pid)
            .with("name", name)
            .child(El::new("vt:lpwstr").with("xmlns:vt", values).text_child(text));
        self.set_entry(PROPERTIES, &key, Some(&property.to_string()))
    }
}
