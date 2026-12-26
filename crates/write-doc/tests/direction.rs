//! How text that runs from right to left looks.
mod util;
use util::*;
use write_doc::{
    CharChange,
    format::{CharFormat, Formats},
    model::Props,
};

fn props_of(xml: &str) -> Props {
    let d = open(&p(&format!("<w:r><w:rPr>{xml}</w:rPr><w:t>x</w:t></w:r>")));
    d.snapshot().body().paras()[0].runs[0].props.clone()
}

fn look(f: &Formats, props: &str) -> CharFormat {
    f.run("Normal", None, &props_of(props))
}

/// Files have two sets of fonts, sizes and weights. Which one counts is said by the run and not by its letters.
#[test]
fn rl08_text_from_right_to_left_has_its_own_look() {
    let d = open(&p(&t("x")));
    let f = Formats::new(d.snapshot());
    let fonts = "<w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\" w:cs=\"Amiri\"/>";
    let both = format!("{fonts}<w:b/><w:iCs/><w:sz w:val=\"20\"/><w:szCs w:val=\"36\"/>");
    let say = |props: &str| {
        let l = look(&f, props);
        (l.ascii.to_string(), l.size, l.bold, l.italic, l.rtl)
    };
    assert_eq!(say(&both), ("Georgia".into(), 10.0, true, false, false));
    assert_eq!(say(&format!("{both}<w:rtl/>")), ("Amiri".into(), 18.0, false, true, true));
    assert_eq!(say(&format!("{both}<w:cs/>")), ("Amiri".into(), 18.0, false, true, false));
    // Without a size of its own it has that of other text.
    let mut files = files(&p(&t("x")));
    files.set("word/styles.xml", format!("<w:styles{}/>", ns()).into_bytes());
    assert_eq!(look(&Formats::new(read(files).snapshot()), "<w:sz w:val=\"30\"/><w:rtl/>").size, 15.0);
}

#[test]
fn rl08_a_change_is_for_both_ways() {
    let d = open(&p(&t("x")));
    let f = Formats::new(d.snapshot());
    let change = |props: &str, c: CharChange| {
        let new = f.change_run("Normal", None, &props_of(props), &c);
        new.iter().map(|(_, xml)| xml.replace("w:", "")).collect::<String>()
    };
    let sizes = "<w:sz w:val=\"24\"/><w:szCs w:val=\"36\"/>";
    // Each of the two sizes takes a step from where it is.
    assert_eq!(change(sizes, CharChange::Grow(true)), "<sz val=\"28\"/><szCs val=\"40\"/>");
    assert_eq!(change(sizes, CharChange::Size(14.0)), "<sz val=\"28\"/><szCs val=\"28\"/>");
    assert_eq!(change("<w:rtl/>", CharChange::Bold(true)), "<b/><bCs/><rtl/>");
    assert_eq!(change("<w:b/><w:bCs/><w:rtl/>", CharChange::Bold(false)), "<rtl/>");
    let own = "<w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\"/>";
    assert_eq!(change(own, CharChange::Font("Amiri".into())), "<rFonts ascii=\"Amiri\" hAnsi=\"Amiri\" cs=\"Amiri\"/>");
}

#[test]
fn rl11_the_font_of_the_theme_follows_the_language() {
    let theme = format!(
        "<a:theme xmlns:a=\"{}\"><a:themeElements><a:fontScheme name=\"x\"><a:minorFont>\
         <a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/>\
         <a:font script=\"Arab\" typeface=\"Arial\"/><a:font script=\"Hebr\" typeface=\"David\"/>\
         <a:font script=\"Uigh\" typeface=\"Microsoft Uighur\"/></a:minorFont></a:fontScheme></a:themeElements></a:theme>",
        write_doc::xml::namespace("a").unwrap()
    );
    for (language, font) in [
        ("w:bidi=\"ar-SA\"", "Arial"),
        ("w:bidi=\"fa-IR\"", "Arial"),
        ("w:bidi=\"he-IL\"", "David"),
        ("w:bidi=\"ug-CN\"", "Microsoft Uighur"),
        ("w:bidi=\"\"", "Arial"),
        ("", "Arial"),
        // The theme has no font for it, so it stays with that for other text.
        ("w:bidi=\"dv-MV\"", "Georgia"),
    ] {
        let mut files = files(&p(&t("x")));
        let settings = format!("<w:settings{}><w:themeFontLang {language}/></w:settings>", ns());
        files.set("word/settings.xml", settings.into_bytes());
        files.set("word/styles.xml", format!("<w:styles{}/>", ns()).into_bytes());
        add(&mut files, "theme", theme.clone());
        let d = read(files);
        let props = "<w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\" w:cstheme=\"minorBidi\"/><w:rtl/>";
        assert_eq!(&*look(&Formats::new(d.snapshot()), props).ascii, font, "{language}");
    }
}
