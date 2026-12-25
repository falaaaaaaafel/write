//! What a document says about proofreading: languages, text to leave alone, and marks to hide.
mod util;
use util::*;
use write_doc::{CharChange, Document, Filled, Paper, format::Formats, language_for, model::*, package::Package};

fn formats(styles: &str) -> Formats {
    let mut p = Package::read(&Document::new(write_doc::Paper::A4).save().unwrap()).unwrap();
    let all = String::from_utf8(p.get("word/styles.xml").unwrap().to_vec()).unwrap();
    p.set("word/styles.xml", all.replace("</w:styles>", &format!("{styles}</w:styles>")).into_bytes());
    Formats::new(Document::open(&p.write().unwrap()).unwrap().snapshot())
}

const QUOTE: &str = "<w:style w:type=\"paragraph\" w:styleId=\"Quote\"><w:name w:val=\"Quote\"/>\
    <w:rPr><w:noProof/><w:lang w:val=\"id-ID\"/></w:rPr></w:style>";

fn props(xml: &str) -> Props {
    write_doc::props_of(&write_doc::xml::parse_fragment(&format!("<x>{xml}</x>")).unwrap())
}

fn say(p: &Props) -> String {
    p.iter().map(|(_, x)| x).collect()
}

#[test]
fn letters_have_a_language_and_can_be_left_alone() {
    let f = formats(QUOTE);
    let of = |style: &str, run: &str| {
        let p = f.proofing(style, None, &props(run));
        (p.language.as_deref().unwrap_or("").to_string(), p.skip)
    };
    assert_eq!(of("Normal", ""), ("en-US".into(), false));
    assert_eq!(of("Normal", "<w:lang w:val=\"id-ID\"/>"), ("id-ID".into(), false));
    // Only what it says about Chinese and Japanese.
    assert_eq!(of("Normal", "<w:lang w:eastAsia=\"ja-JP\"/>"), ("en-US".into(), false));
    assert_eq!(of("Quote", ""), ("id-ID".into(), true));
    assert_eq!(of("Quote", "<w:noProof w:val=\"0\"/>"), ("id-ID".into(), false));
}

#[test]
fn the_language_changes_and_only_what_is_needed_is_written() {
    let f = formats(QUOTE);
    let run = |style: &str, start: &str, c: CharChange| say(&f.change_run(style, None, &props(start), &c));
    let to = |tag: &str| CharChange::Language(tag.into());
    assert_eq!(run("Normal", "", to("id-ID")), "<w:lang w:val=\"id-ID\"/>");
    assert_eq!(run("Normal", "<w:lang w:val=\"id-ID\"/>", to("en-US")), "");
    let both = "<w:lang w:val=\"id-ID\" w:eastAsia=\"ja-JP\"/>";
    assert_eq!(run("Normal", both, to("en-GB")), "<w:lang w:eastAsia=\"ja-JP\" w:val=\"en-GB\"/>");
    assert_eq!(run("Normal", "", CharChange::Unchecked(true)), "<w:noProof/>");
    assert_eq!(run("Normal", "<w:noProof/>", CharChange::Unchecked(false)), "");
    assert_eq!(run("Quote", "", CharChange::Unchecked(false)), "<w:noProof w:val=\"0\"/>");
    assert_eq!(run("Quote", "", CharChange::Unchecked(true)), "");
}

#[test]
fn a_document_can_hide_its_mistakes() {
    let mut d = open(&p(&t("a")));
    assert!(!d.snapshot().hides_mistakes());
    d.edit(None, |e| e.hide_mistakes(true).map(|()| None)).unwrap();
    assert!(d.snapshot().hides_mistakes());
    assert!(part(&d, "word/settings.xml").contains("<w:hideSpellingErrors/>"));
    d.edit(None, |e| e.hide_mistakes(false).map(|()| None)).unwrap();
    assert!(!d.snapshot().hides_mistakes());
}

/// Word does not look at a text again that it says to have read already.
#[test]
fn a_text_that_changed_was_not_proofread() {
    let state = "<w:proofState w:spelling=\"clean\" w:grammar=\"clean\"/>";
    let mut p = files(&util::p(&t("a word")));
    let all = String::from_utf8(p.get("word/settings.xml").unwrap().to_vec()).unwrap();
    let end = all.rfind("</w:settings>").unwrap();
    p.set("word/settings.xml", format!("{}{state}{}", &all[..end], &all[end..]).into_bytes());
    let mut d = Document::open(&p.write().unwrap()).unwrap();
    assert!(part(&d, "word/settings.xml").contains(state));
    let kept = part(&d, "word/settings.xml");
    let at = at(&d, 0, 1);
    d.edit(None, |e| e.insert_text(at, "x", None).map(|_| None)).unwrap();
    assert_eq!(part(&d, "word/settings.xml"), kept.replace(state, ""));
    d.undo().unwrap();
    assert!(part(&d, "word/settings.xml").contains(state));
}

/// What others worked out is not the text of the writer. What a link says is.
#[test]
fn the_text_of_fields_is_known() {
    let body = p(&(t("one ") + &field("REF x", "two") + &t(" three")))
        + &p(&(t("see ") + &field("HYPERLINK \"x\"", "here")))
        + "<w:p><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>TOC \\o</w:instrText></w:r>\
           <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>first</w:t></w:r></w:p>"
        + &p(&t("middle"))
        + "<w:p><w:r><w:t>last</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r><w:r><w:t>own</w:t></w:r></w:p>";
    let d = open(&body);
    let story = d.snapshot().body();
    let mut filled = Filled::default();
    // It says the same when it remembers them.
    for _ in 0..2 {
        let mut own = Vec::new();
        for (p, parts) in story.paras().iter().zip(filled.of(&story.paras())) {
            let there = |at: &usize| parts.iter().any(|r| r.contains(at));
            let left = p.seen_in(0..usize::MAX).into_iter().filter(|(at, _)| !there(at));
            own.push(left.map(|(_, c)| c).collect::<String>());
        }
        assert_eq!(own, ["one  three", "see here", "", "", "own"]);
    }
}

#[test]
fn a_new_document_is_in_the_language_of_the_system() {
    let of = [
        ("id_ID.UTF-8", "id-ID"),
        ("en_GB", "en-GB"),
        ("de_AT@euro", "de-AT"),
        ("id", "id"),
        ("C.UTF-8", "en-US"),
        ("POSIX", "en-US"),
        ("", "en-US"),
        ("x\"/><y", "en-US"),
    ];
    for (locale, tag) in of {
        assert_eq!(language_for(locale), tag, "{locale}");
    }
    let d = Document::new_in(Paper::A4, "id-ID");
    let s = d.snapshot();
    let p = s.body().paras()[0].clone();
    let formats = write_doc::format::Formats::new(s);
    assert_eq!(
        formats.proofing(&formats.style_of(&p.props), None, &Default::default()).language.as_deref(),
        Some("id-ID")
    );
}
