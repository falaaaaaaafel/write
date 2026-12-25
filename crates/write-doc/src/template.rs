//! The package behind File > New: plain styles that Word and Write show the same way.
use crate::{
    Result,
    package::Package,
    xml::{El, namespace, parse_fragment},
};

const TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.";

/// Paper for new documents, in twentieths of a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paper {
    A4,
    Letter,
}

/// The language of a new document, by the locale of the system: `id-ID` for `id_ID.UTF-8`. English where it says none.
pub fn language_for(locale: &str) -> String {
    let name = locale.split(['.', '@']).next().unwrap_or("").replace('_', "-");
    let (language, country) = name.split_once('-').unwrap_or((&name, ""));
    let letters = |s: &str, n: std::ops::RangeInclusive<usize>| {
        n.contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric())
    };
    match letters(language, 2..=3) && (country.is_empty() || letters(country, 2..=4)) {
        true if country.is_empty() => language.to_ascii_lowercase(),
        true => format!("{}-{}", language.to_ascii_lowercase(), country.to_ascii_uppercase()),
        false => "en-US".into(),
    }
}

impl Paper {
    /// Letter is used in North America and a few other countries, A4 everywhere else.
    pub fn for_locale(locale: &str) -> Paper {
        let region = locale.split(['.', '@']).next().unwrap_or("").rsplit(['_', '-']).next().unwrap_or("");
        match region {
            "US" | "CA" | "MX" | "PH" | "CL" | "CO" | "VE" | "GT" | "CR" | "PA" | "SV" | "NI" | "PR" | "DO" => {
                Paper::Letter
            }
            _ => Paper::A4,
        }
    }
    fn size(self) -> (u32, u32) {
        match self {
            Paper::A4 => (11906, 16838),
            Paper::Letter => (12240, 15840),
        }
    }
}

pub fn blank(paper: Paper, language: &str) -> Result<Package> {
    let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
    let ns = |p: &str| format!(" xmlns:{p}=\"{}\"", namespace(p).expect("a known prefix"));
    let (w, r) = (ns("w"), ns("r"));
    let (width, height) = paper.size();
    let document = format!(
        "{head}<w:document{w}{r}><w:body><w:p/><w:sectPr><w:pgSz w:w=\"{width}\" w:h=\"{height}\"/>\
         <w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/>\
         <w:cols w:space=\"708\"/><w:docGrid w:linePitch=\"360\"/></w:sectPr></w:body></w:document>"
    );
    let settings = format!(
        "{head}<w:settings{w}><w:zoom w:percent=\"100\"/><w:defaultTabStop w:val=\"720\"/><w:characterSpacingControl w:val=\"doNotCompress\"/>\
         <w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat>\
         <w:decimalSymbol w:val=\".\"/><w:listSeparator w:val=\",\"/></w:settings>"
    );
    let mut p = Package::empty();
    let mut part = |name: &str, kind: &str, link: &str, from: &str, body: String| -> Result<()> {
        p.add_named(name, &format!("{TYPE}{kind}+xml"), body.into_bytes())?;
        p.add_rel(from, link, name, false).map(drop)
    };
    part("word/document.xml", "document.main", "officeDocument", "", document)?;
    part(
        "word/styles.xml",
        "styles",
        "styles",
        "word/document.xml",
        format!("{head}<w:styles{w}>{}</w:styles>", sheet(language)),
    )?;
    part("word/settings.xml", "settings", "settings", "word/document.xml", settings)?;
    Ok(p)
}

/// What Word goes by when a document has no styles at all (ST-23).
pub const WITHOUT_STYLES: &str = "<w:docDefaults><w:rPrDefault><w:rPr>\
    <w:rFonts w:ascii=\"Aptos\" w:hAnsi=\"Aptos\" w:eastAsia=\"Aptos\" w:cs=\"Arial\"/>\
    <w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/></w:rPr></w:rPrDefault>\
    <w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"278\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>";

/// The styles of an empty document, one by one, and those that it gets once something needs them.
pub fn styles() -> Vec<El> {
    let all = format!("<x>{}{}</x>", sheet("en-US"), for_tables() + &for_indexes() + &for_notes());
    let all = parse_fragment(&all).expect("the built-in styles are valid");
    all.els().cloned().collect()
}

/// The styles for the lines in tables of contents and lists of figures.
fn for_tables() -> String {
    let style = |id: &str, name: &str, more: &str, order: u32, after: u32| {
        format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/>\
             {more}<w:uiPriority w:val=\"{order}\"/><w:unhideWhenUsed/><w:pPr><w:spacing w:after=\"{after}\"/></w:pPr></w:style>"
        )
    };
    let level = |n: u32| style(&format!("TOC{n}"), &format!("toc {n}"), "<w:autoRedefine/>", 39, 100);
    // It looks like a heading, but is none.
    let title = "<w:style w:type=\"paragraph\" w:styleId=\"TOCHeading\"><w:name w:val=\"TOC Heading\"/><w:basedOn w:val=\"Heading1\"/>\
                 <w:next w:val=\"Normal\"/><w:uiPriority w:val=\"39\"/><w:unhideWhenUsed/><w:qFormat/>\
                 <w:pPr><w:outlineLvl w:val=\"9\"/></w:pPr></w:style>";
    let lists =
        style("TableofFigures", "table of figures", "", 99, 0) + &style("Bibliography", "Bibliography", "", 37, 0);
    (1..=9).map(level).collect::<String>() + &lists + title
}

/// The styles for the lines of indexes and tables of authorities.
fn for_indexes() -> String {
    let row = |id: &str, name: &str, more: &str, level: u32| {
        format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/>\
             {more}<w:uiPriority w:val=\"99\"/><w:unhideWhenUsed/><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/>\
             <w:ind w:left=\"{}\" w:hanging=\"220\"/></w:pPr></w:style>",
            220 * level
        )
    };
    let title = |id: &str, name: &str, next: &str, space: &str, size: &str| {
        format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"{next}\"/>\
             <w:uiPriority w:val=\"99\"/><w:unhideWhenUsed/>{space}<w:rPr>\
             <w:rFonts w:asciiTheme=\"majorHAnsi\" w:eastAsiaTheme=\"majorEastAsia\" w:hAnsiTheme=\"majorHAnsi\" w:cstheme=\"majorBidi\"/>\
             <w:b/><w:bCs/>{size}</w:rPr></w:style>"
        )
    };
    let level = |n: u32| row(&format!("Index{n}"), &format!("index {n}"), "<w:autoRedefine/>", n);
    let space = "<w:pPr><w:spacing w:before=\"120\"/></w:pPr>";
    (1..=9).map(level).collect::<String>()
        + &title("IndexHeading", "index heading", "Index1", "", "")
        + &row("TableofAuthorities", "table of authorities", "", 1)
        + &title("TOAHeading", "toa heading", "Normal", space, "<w:sz w:val=\"24\"/><w:szCs w:val=\"24\"/>")
}

/// The styles for footnotes and endnotes, and for the marks that lead to them.
fn for_notes() -> String {
    let style = |kind: &str, id: &str, name: &str, base: &str, look: &str| {
        format!(
            "<w:style w:type=\"{kind}\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"{base}\"/>\
             <w:uiPriority w:val=\"99\"/><w:unhideWhenUsed/>{look}</w:style>"
        )
    };
    let small = "<w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr>\
                 <w:rPr><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/></w:rPr>";
    let raised = "<w:rPr><w:vertAlign w:val=\"superscript\"/></w:rPr>";
    let of = |id: &str, name: &str| {
        style("paragraph", &format!("{id}Text"), &format!("{name} text"), "Normal", small)
            + &style(
                "character",
                &format!("{id}Reference"),
                &format!("{name} reference"),
                "DefaultParagraphFont",
                raised,
            )
    };
    of("Footnote", "footnote") + &of("Endnote", "endnote")
}

fn sheet(language: &str) -> String {
    let mut s = format!(
        "<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:eastAsia=\"Calibri\" w:cs=\"Calibri\"/>\
         <w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/><w:lang w:val=\"{language}\" w:eastAsia=\"en-US\" w:bidi=\"ar-SA\"/></w:rPr></w:rPrDefault>\
         <w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"259\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
         <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>\
         <w:style w:type=\"character\" w:default=\"1\" w:styleId=\"DefaultParagraphFont\"><w:name w:val=\"Default Paragraph Font\"/><w:uiPriority w:val=\"1\"/><w:semiHidden/></w:style>\
         <w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:uiPriority w:val=\"99\"/><w:semiHidden/>\
         <w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>\
         <w:style w:type=\"numbering\" w:default=\"1\" w:styleId=\"NoList\"><w:name w:val=\"No List\"/><w:uiPriority w:val=\"99\"/><w:semiHidden/></w:style>",
    );
    let mut para = |id: &str, name: &str, order: u32, next: &str, ppr: &str, rpr: &str| {
        let next = if next.is_empty() { String::new() } else { format!("<w:next w:val=\"{next}\"/>") };
        // The last ones are for places of their own and not for the gallery. Headings that few documents need
        // are there once something uses them.
        let quick = match order {
            99.. => "",
            _ if matches!(name, "heading 7" | "heading 8" | "heading 9") => "<w:semiHidden/><w:unhideWhenUsed/>",
            _ => "<w:qFormat/>",
        };
        s.push_str(&format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/>{next}<w:uiPriority w:val=\"{order}\"/>{quick}<w:pPr>{ppr}</w:pPr><w:rPr>{rpr}</w:rPr></w:style>"
        ));
    };
    para("NoSpacing", "No Spacing", 1, "", "<w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/>", "");
    for (n, (size, before, color, more)) in [
        (36, 360, "1F3FA8", ""),
        (28, 240, "1F3FA8", ""),
        (24, 200, "1B2A52", ""),
        (22, 160, "1F3FA8", "<w:i/><w:iCs/>"),
        (22, 120, "1F3FA8", ""),
        (22, 120, "5A6684", "<w:i/><w:iCs/>"),
        (22, 120, "5A6684", ""),
        (22, 120, "5A6684", "<w:i/><w:iCs/>"),
        (22, 120, "5A6684", ""),
    ]
    .into_iter()
    .enumerate()
    {
        let level = n + 1;
        para(
            &format!("Heading{level}"),
            &format!("heading {level}"),
            9,
            "Normal",
            &format!(
                "<w:keepNext/><w:keepLines/><w:spacing w:before=\"{before}\" w:after=\"80\"/><w:outlineLvl w:val=\"{n}\"/>"
            ),
            &format!(
                "<w:b/><w:bCs/>{more}<w:color w:val=\"{color}\"/><w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>"
            ),
        );
    }
    para(
        "Title",
        "Title",
        10,
        "Normal",
        "<w:spacing w:after=\"80\" w:line=\"240\" w:lineRule=\"auto\"/><w:contextualSpacing/>",
        "<w:b/><w:bCs/><w:color w:val=\"1B2A52\"/><w:spacing w:val=\"-10\"/><w:kern w:val=\"28\"/><w:sz w:val=\"56\"/><w:szCs w:val=\"56\"/>",
    );
    para(
        "Subtitle",
        "Subtitle",
        11,
        "Normal",
        "",
        "<w:color w:val=\"5A6684\"/><w:sz w:val=\"28\"/><w:szCs w:val=\"28\"/>",
    );
    para(
        "Quote",
        "Quote",
        29,
        "Normal",
        "<w:pBdr><w:left w:val=\"single\" w:sz=\"18\" w:space=\"12\" w:color=\"8FA3E8\"/></w:pBdr><w:spacing w:before=\"160\"/><w:ind w:left=\"567\" w:right=\"567\"/>",
        "<w:i/><w:iCs/><w:color w:val=\"404040\"/>",
    );
    para("ListParagraph", "List Paragraph", 34, "", "<w:ind w:left=\"720\"/><w:contextualSpacing/>", "");
    para(
        "Caption",
        "caption",
        35,
        "Normal",
        "<w:spacing w:after=\"200\" w:line=\"240\" w:lineRule=\"auto\"/>",
        "<w:i/><w:iCs/><w:color w:val=\"5A6684\"/><w:sz w:val=\"18\"/><w:szCs w:val=\"18\"/>",
    );
    para(
        "Header",
        "header",
        99,
        "",
        "<w:tabs><w:tab w:val=\"center\" w:pos=\"4680\"/><w:tab w:val=\"right\" w:pos=\"9360\"/></w:tabs><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/>",
        "",
    );
    para(
        "Footer",
        "footer",
        99,
        "",
        "<w:tabs><w:tab w:val=\"center\" w:pos=\"4680\"/><w:tab w:val=\"right\" w:pos=\"9360\"/></w:tabs><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/>",
        "",
    );
    let mut chr = |id: &str, name: &str, order: u32, rpr: &str| {
        let quick = if order < 99 { "<w:qFormat/>" } else { "" };
        s.push_str(&format!(
            "<w:style w:type=\"character\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"DefaultParagraphFont\"/><w:uiPriority w:val=\"{order}\"/>{quick}<w:rPr>{rpr}</w:rPr></w:style>"
        ));
    };
    chr("Strong", "Strong", 22, "<w:b/><w:bCs/>");
    chr("Emphasis", "Emphasis", 20, "<w:i/><w:iCs/>");
    chr("Hyperlink", "Hyperlink", 99, "<w:color w:val=\"6A3FBF\"/><w:u w:val=\"single\"/>");
    let edges: String = ["top", "left", "bottom", "right", "insideH", "insideV"]
        .map(|e| format!("<w:{e} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/>"))
        .concat();
    s + &format!(
        "<w:style w:type=\"table\" w:styleId=\"TableGrid\"><w:name w:val=\"Table Grid\"/><w:basedOn w:val=\"TableNormal\"/><w:uiPriority w:val=\"39\"/>\
         <w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:tblPr><w:tblBorders>{edges}</w:tblBorders></w:tblPr></w:style>"
    )
}
