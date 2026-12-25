//! Tables of authorities: which courts, laws and books a text refers to, and on which pages.
mod util;
use util::*;
use write_doc::{
    Authorities, Entry,
    authorities::{AuthorityMark, AuthorityPlan},
    code::Code,
    format::Formats,
    rich::Rich,
};

fn mark(code: &str) -> String {
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = code.replace('"', "&quot;");
    format!("{}<w:r><w:instrText xml:space=\"preserve\"> {code} </w:instrText></w:r>{}", c("begin"), c("end"))
}

/// The text of the body, a line for each paragraph.
fn lines(d: &write_doc::Document) -> Vec<String> {
    d.snapshot().body().paras().iter().map(|p| p.plain().replace('\t', "→")).collect()
}

/// What a table says about some marks, each in a paragraph on a page of its own.
fn says(marks: &[&str], code: &str) -> Vec<String> {
    let body: String = marks.iter().map(|m| p(&mark(m))).collect();
    let mut d = open(&(body + &p(&field(code, "")) + &p(&t("Last"))));
    freshen(&mut d);
    let all = lines(&d);
    all[marks.len()..all.len() - 1].iter().filter(|l| !l.is_empty()).cloned().collect()
}

const MARKS: [&str; 5] = [
    r#"TA \l "Roe v. Example Co., 789 F. Supp. 3d 10" \s "Roe" \c 1"#,
    r#"TA \l "Doe v. Roe, 123 F.4th 456 (9th Cir. 2025)" \s "Doe v. Roe" \c 1"#,
    r#"TA \l "Example Records Act § 12" \s "Records Act" \c 2"#,
    r#"TA \s "Doe v. Roe""#,
    r#"TA \s "Records Act" \b"#,
];

#[test]
fn a_table_lists_the_authorities_of_a_category_with_their_pages() {
    let cases = ["Cases", "Doe v. Roe, 123 F.4th 456 (9th Cir. 2025)→2, 4", "Roe v. Example Co., 789 F. Supp. 3d 10→1"];
    assert_eq!(says(&MARKS, r#"TOA \h \c "1" \p"#), cases);
    assert_eq!(says(&MARKS, r#"TOA \c "1""#), cases[1..]);
    assert_eq!(says(&MARKS, r#"TOA \h \c "2""#), ["Statutes", "Example Records Act § 12→3, 5"]);
    let own_signs = r#"TOA \c "2" \e ": " \l "; ""#;
    assert_eq!(says(&MARKS, own_signs), ["Example Records Act § 12: 3; 5"]);
    assert_eq!(says(&MARKS, r#"TOA \h \c "3""#), ["No table of authorities entries found."]);
    // Categories from 8 on have a number for a name.
    assert_eq!(says(&[r#"TA \l "Bill" \s "Bill" \c 9"#], r#"TOA \h \c "9""#), ["9", "Bill→1"]);
}

#[test]
fn an_authority_on_many_pages_is_passim() {
    let marks = [MARKS[1], MARKS[3], MARKS[3], MARKS[3], MARKS[3]];
    let name = "Doe v. Roe, 123 F.4th 456 (9th Cir. 2025)";
    assert_eq!(says(&marks, r#"TOA \c "1" \p"#), [format!("{name}→passim")]);
    assert_eq!(says(&marks[1..], r#"TOA \c "1" \p"#), ["No table of authorities entries found."]);
    assert_eq!(says(&marks[..4], r#"TOA \c "1" \p"#), [format!("{name}→1, 2, 3, 4")]);
    assert_eq!(says(&marks, r#"TOA \c "1""#), [format!("{name}→1, 2, 3, 4, 5")]);
}

#[test]
fn a_new_table_is_written_as_word_does() {
    let slanted = mark(r#"TA \l "Doe@, 123" \s "Doe" \c 1"#).replace(
        "Doe@",
        "</w:instrText></w:r><w:r><w:rPr><w:i/></w:rPr><w:instrText>Doe</w:instrText></w:r><w:r><w:instrText>",
    );
    let mut d = open(&(p(&(t("One") + &slanted)) + &p(&field(r#"TOA \h \c "1" \p"#, "")) + &p(&t("Last"))));
    freshen(&mut d);
    assert_eq!(lines(&d), ["One", "Cases", "Doe, 123→1", "", "Last"]);
    let xml = part(&d, "word/document.xml");
    let tabs =
        "<w:tabs><w:tab w:val=\"right\" w:leader=\"dot\" w:pos=\"9350\"/></w:tabs><w:rPr><w:noProof/></w:rPr></w:pPr>";
    let run = |look: &str, what: &str| format!("<w:r><w:rPr>{look}<w:noProof/></w:rPr>{what}</w:r>");
    let head = format!("<w:p><w:pPr><w:pStyle w:val=\"TOAHeading\"/>{tabs}<w:r><w:fldChar w:fldCharType=\"begin\"/>");
    let row = [
        run("<w:i/>", "<w:t>Doe</w:t>"),
        run("", "<w:t>, 123</w:t><w:tab/><w:t>1</w:t>"),
        "</w:p><w:p><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p>".into(),
    ];
    let row = format!("<w:p><w:pPr><w:pStyle w:val=\"TableofAuthorities\"/>{tabs}{}", row.concat());
    assert!(xml.contains(&head) && xml.contains(&row), "{xml}");
    assert_eq!(freshen(&mut d), []);
    // Without the looks that it has in the text.
    let mut d = open(&(p(&(t("One") + &slanted)) + &p(&field(r#"TOA \c "1" \f"#, "")) + &p(&t("Last"))));
    freshen(&mut d);
    assert_eq!(lines(&d), ["One", "Doe, 123→1", "", "Last"]);
    assert!(!part(&d, "word/document.xml").contains("<w:i/><w:noProof/>"));
}

#[test]
fn what_a_writer_made_of_the_rows_stays() {
    // The name of the category in another language, and a name that was slanted by hand.
    let c = |kind: &str| format!("<w:r><w:fldChar w:fldCharType=\"{kind}\"/></w:r>");
    let code = r#"<w:r><w:instrText xml:space="preserve"> TOA \h \c "1" </w:instrText></w:r>"#;
    let slanted = "<w:r><w:rPr><w:i/></w:rPr><w:t>Doe v. Roe</w:t></w:r>";
    let rows = [
        styled("TOAHeading", &(c("begin") + code + &c("separate") + &t("Putusan"))),
        styled(
            "TableofAuthorities",
            &(slanted.to_string() + &t(", 123 F.4th 456 (9th Cir. 2025)\t") + &t("2") + &c("end")),
        ),
    ];
    let marks = p(&mark(MARKS[0])) + &p(&mark(MARKS[1]));
    let mut package = files(&(marks + &rows.concat().replace('\t', "</w:t><w:tab/><w:t>") + &p(&t("Last"))));
    let styles = String::from_utf8(package.get("word/styles.xml").unwrap().to_vec()).unwrap();
    let own = |id: &str, name: &str| {
        format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/></w:style>")
    };
    let own = own("TOAHeading", "toa heading") + &own("TableofAuthorities", "table of authorities") + "</w:styles>";
    package.set("word/styles.xml", styles.replace("</w:styles>", &own).into_bytes());
    let mut d = read(package);
    freshen(&mut d);
    let name = "Doe v. Roe, 123 F.4th 456 (9th Cir. 2025)→2";
    assert_eq!(lines(&d)[2..5], ["Putusan", name, "Roe v. Example Co., 789 F. Supp. 3d 10→1"]);
    assert!(part(&d, "word/document.xml").contains(slanted));
}

#[test]
fn the_code_of_a_table_says_what_it_was_read_from() {
    let codes = [
        r#"TOA \h \c "1" \p"#,
        r#"TOA \c "3" \e ": " \l "; " \g " to " \f"#,
        r#"TOA \b Part \c "12" \s chapter \d ".""#,
    ];
    for code in codes {
        let plan = AuthorityPlan::read(&Code::read(code)).unwrap();
        assert_eq!(AuthorityPlan::read(&Code::read(&plan.code())).unwrap(), plan, "{code} became {}", plan.code());
    }
    assert_eq!(AuthorityPlan::read(&Code::read(codes[0])).unwrap().code(), codes[0]);
    assert_eq!(AuthorityPlan::read(&Code::read("INDEX")), None);
}

#[test]
fn tables_go_between_paragraphs_one_for_each_category() {
    let body: String = MARKS.iter().map(|m| p(&mark(m))).collect();
    let mut d = open(&(body + &p("")));
    let of = |category: usize| {
        let plan = AuthorityPlan { category, heading: true, passim: true, ..AuthorityPlan::default() };
        Authorities { plan, leader: None }
    };
    let formats = Formats::new(d.snapshot());
    assert_eq!(d.snapshot().categories(&formats), [1, 2]);
    let end = at(&d, 5, 0);
    d.edit(None, |e| e.insert_authorities(end, &[of(1), of(2)], &mut Vec::new()).map(|_| None)).unwrap();
    freshen(&mut d);
    let all = lines(&d);
    assert_eq!(all[5], "Cases");
    assert_eq!(all[8..], ["", "Statutes", "Example Records Act § 12→3, 5", ""]);
    assert!(part(&d, "word/document.xml").contains(r#"<w:tab w:val="right" w:pos="9350"/>"#));
}

#[test]
fn a_mark_for_an_authority_is_written_as_word_does() {
    let mut d = open(&p(&t("See Doe v. Roe, 123")));
    let mut long = Rich::default();
    let slanted = write_doc::model::Props::default().with("i", Some("<w:i/>"));
    long.add("Doe v. Roe", &slanted);
    long.add(", 123", &Default::default());
    let mark = AuthorityMark { long: Some(long), short: "Doe".into(), category: Some(1), ..Default::default() };
    let end = at(&d, 0, 19);
    d.edit(None, |e| e.put_mark(end, &mark.code()).map(|_| None)).unwrap();
    let xml = part(&d, "word/document.xml");
    let run =
        |look: &str, code: &str| format!("<w:r>{look}<w:instrText xml:space=\"preserve\">{code}</w:instrText></w:r>");
    let first = "<w:instrText xml:space=\"preserve\"> TA \\l \"</w:instrText></w:r>";
    assert!(xml.contains(&(first.to_string() + &run("<w:rPr><w:i/></w:rPr>", "Doe v. Roe"))), "{xml}");
    assert!(xml.contains(", 123\" \\s \"Doe\" \\c 1 </w:instrText>"), "{xml}");
    let formats = Formats::new(d.snapshot());
    assert_eq!(d.snapshot().entries(&formats).pop().unwrap().1, Entry::Authority(mark));
}
