//! Text that runs from right to left: Arabic, Hebrew, Syriac and Thaana.
mod util;
use util::*;
use write_doc::Document;
use write_layout::{Layout, What, line::ParaBox};

/// A run of right-to-left text in a font.
fn rtl(font: &str, props: &str, text: &str) -> String {
    format!(
        "<w:r><w:rPr><w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:cs=\"{font}\"/>{props}<w:rtl/></w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>"
    )
}

fn right(runs: &str) -> String {
    format!("<w:p><w:pPr><w:bidi/></w:pPr>{runs}</w:p>")
}

fn first(l: &Layout) -> &ParaBox {
    let text = l.pages[0].items.iter().find_map(|i| match &i.what {
        What::Text { para, .. } => Some(para),
        _ => None,
    });
    text.expect("no text")
}

/// The families that the letters of the first paragraph are drawn with, without repeats.
fn families(body: &str) -> Vec<String> {
    let mut e = engine();
    let l = e.layout(open(body).snapshot());
    let s = &first(&l).shaped;
    let mut out: Vec<String> =
        s.clusters.iter().map(|c| e.fonts.face(s.looks[usize::from(c.look)].face).family.clone()).collect();
    out.dedup();
    out
}

/// The shapes that stand for the letters of the first paragraph, in the order they are read.
fn glyphs(body: &str) -> Vec<u32> {
    glyphs_in(&open(body))
}

fn glyphs_in(d: &Document) -> Vec<u32> {
    let l = lay(d);
    let s = &first(&l).shaped;
    s.clusters
        .iter()
        .flat_map(|c| s.glyphs[c.glyphs.start as usize..c.glyphs.end as usize].iter().map(|g| g.id))
        .collect()
}

fn width(body: &str) -> f32 {
    let l = lay(&open(body));
    first(&l).shaped.clusters.iter().map(|c| c.width).sum()
}

/// Between text that runs one way and text that runs the other, the caret has two places.
#[test]
fn rl12_the_caret_stays_with_one_of_two_letters() {
    let plain = |text: &str| format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>");
    let body = format!("<w:p>{}{}{}</w:p>", plain("ab"), rtl("Arial", "", "אבג"), plain("cd"));
    let l = lay(&open(&body));
    let p = first(&l);
    let at = |at, end| p.caret_x(0, at, end);
    // On the line that is: a b ג ב א c d.
    let (left, right) = (at(2, true), at(5, false));
    assert!(right > left + 10.0);
    near(at(2, false), right);
    near(at(5, true), left);
    assert!(at(3, false) < right && at(3, false) > at(4, false) && at(4, false) > left);
    near(at(3, true), at(3, false));
    // A click on either side of a letter puts the caret there.
    for (x, want) in [
        (left - 1.0, (2, true)),
        (left + 1.0, (5, true)),
        (right - 1.0, (2, false)),
        (right + 1.0, (5, false)),
        (at(3, false) + 0.5, (3, false)),
    ] {
        let (n, end) = p.hit(0, x);
        assert_eq!((n, end), want, "at {x} of {left} to {right}");
        assert!((at(n, end) - x).abs() < 1.5, "the caret goes to where the click was");
    }
    near(p.edges(0).1, at(7, false));
    // The paragraph ends on its own side, also after text that runs the other way.
    let l = lay(&open(&format!("<w:p>{}{}</w:p>", plain("ab"), rtl("Arial", "", "אבג"))));
    let p = first(&l);
    let (begin, end) = p.edges(0);
    near(end, p.caret_x(0, 2, false));
    near(end, p.caret_x(0, 5, false));
    near(p.caret_x(0, 5, true), p.caret_x(0, 2, true));
    assert_eq!((p.hit(0, begin - 9.0), p.hit(0, end + 9.0)), ((0, false), (5, false)));
}

/// Beside a line is before or after all of its text, also where the first or the last word runs the other way.
#[test]
fn rl12_a_click_beside_the_text() {
    let latin = "<w:r><w:t xml:space=\"preserve\">ab</w:t></w:r>";
    let l = lay(&open(&right(&[latin, &rtl("Arial", "", "אבג"), latin].concat())));
    let p = first(&l);
    let (begin, end) = p.edges(0);
    assert!(begin > end);
    assert_eq!((p.hit(0, begin + 9.0), p.hit(0, end - 9.0)), ((0, true), (7, false)));
    near(p.caret_x(0, 0, true), begin);
    near(p.caret_x(0, 7, false), end);
    // The place before the first letter is on its left, in the midst of the line.
    assert!(p.caret_x(0, 0, false) < begin - 5.0);
    // A line break is not text.
    let breaks = [&rtl("Arial", "", "אבג"), "<w:r><w:br/></w:r>", latin].concat();
    let l = lay(&open(&format!("<w:p>{breaks}</w:p>")));
    let p = first(&l);
    let (begin, end) = p.edges(0);
    assert_eq!((p.hit(0, begin - 9.0), p.hit(0, end + 9.0)), ((0, true), (3, false)));
    near(p.caret_x(0, 0, true), begin);
}

/// Which font holds is said by the run. Letters that nobody marked have the one for other text.
#[test]
fn st13_unmarked_letters_have_the_first_font() {
    let run = |text: &str, more: &str| {
        let fonts = "<w:rFonts w:ascii=\"Amiri\" w:hAnsi=\"Scheherazade New\" w:cs=\"Arial\"/>";
        families(&right(&format!("<w:r><w:rPr>{fonts}{more}</w:rPr><w:t>{text}</w:t></w:r>")))
    };
    assert_eq!(run("محمد", ""), ["Amiri"]);
    assert_eq!(run("ﷺ", ""), ["Amiri"]);
    assert_eq!(run("محمد", "<w:rtl/>"), ["Arimo Rtl CF"]);
    assert_eq!(run("محمد", "<w:cs/>"), ["Arimo Rtl CF"]);
}

#[test]
fn rl01_a_word_is_drawn_with_one_font() {
    // Not every font for Arabic has the letters of Urdu, Malay and Javanese.
    for text in
        ["یہ ایک جملہ ہے جس میں ٹ ڈ ڑ ہیں", "بهاس ملايو چڠڤݢڽ", "ڎڟڮۑڠ بِسْمِ ٱللَّهِ", "קָמַץ", "ދިވެހި", "ܫܠܡܐ", "ܫـܠܡܐ", "ܫَܠܡܐ"]
    {
        for font in ["Arial", "Traditional Arabic", "Amiri Quran", "Garamond", "David", "KFGQPC HAFS", "No Such Font"] {
            for word in text.split(' ') {
                assert_eq!(families(&right(&rtl(font, "", word))).len(), 1, "{font}: {word}");
            }
        }
    }
}

/// A sign that a font lacks is drawn with another one. The word beside it stays as it is.
#[test]
fn rl01_a_sign_does_not_take_the_word_beside_it_along() {
    let of = |text: &str| families(&right(&rtl("DigitalKhatt New Madina", "", text)));
    assert_eq!(of("\u{FD3F}قَالَ\u{FD3E}"), ["Amiri Quran", "DigitalKhatt New Madina", "Amiri Quran"]);
    // The digits of a verse are drawn in its sign, which takes one font for all of them.
    assert_eq!(of("قَالَ \u{6DD}٢٥٥\u{FD3E}"), ["DigitalKhatt New Madina", "Amiri Quran"]);
    assert_eq!(glyphs(&right(&rtl("DigitalKhatt New Madina", "", "\u{6DD}٢٥٥\u{FD3E}"))).len(), 2);
    // So it is with those of Persian and Urdu, which this font lacks although it has the sign.
    assert_eq!(of("\u{6DD}٢٥٥").len(), 1);
    assert_eq!(of("\u{6DD}۲۵۵").len(), 1);
    assert_eq!(of("قَالَ، قَالَ؟").len(), 4);
}

/// The Tanzil text has these two signs once each, in 11:41 and 12:11.
#[test]
fn rl14_the_madina_font_has_all_signs_of_the_quran() {
    let of = |text: &str| families(&right(&rtl("DigitalKhatt New Madina", "", text)));
    for word in ["مَجْر۪ىٰهَا", "تَأْمَ۫نَّا"] {
        assert_eq!(of(word), ["DigitalKhatt New Madina"], "{word}");
    }
    // As wide as in the font of the King Fahd Complex. Its own is meant for lines that are filled.
    near(width(&right(&rtl("DigitalKhatt New Madina", "<w:szCs w:val=\"200\"/>", " "))), 22.0);
}

/// Letters of two fonts do not join, so a word that changes colour is still one word.
#[test]
fn rl01_a_word_in_two_colours_is_drawn_with_one_font() {
    let red = "<w:color w:val=\"FF0000\"/>";
    // Only the second part has a letter that the stand-in for Arial lacks.
    let parts = [rtl("Arial", "", "اتو"), rtl("Arial", red, "ࢮ")].concat();
    assert_eq!(families(&right(&rtl("Arial", "", "اتو"))), ["Arimo Rtl CF"]);
    assert_eq!(families(&right(&parts)).len(), 1);
}

#[test]
fn rl02_the_name_of_a_font_can_say_that_it_is_bold() {
    let of = |font: &str, props: &str| width(&right(&rtl(font, props, "محمد بن عبد الله")));
    near(of("Arial Bold", ""), of("Arial", "<w:bCs/>"));
    assert!((of("Arial Bold", "") - of("Arial", "")).abs() > 0.1);
}

#[test]
fn rl02_fonts_of_word_have_stand_ins_for_arabic_and_hebrew() {
    let of = |font: &str, text: &str| families(&right(&rtl(font, "", text))).join(", ");
    for (font, arabic, hebrew) in [
        ("Arial", "Arimo Rtl CF", "Arimo Rtl CF"),
        ("Times New Roman", "Tinos Rtl CF", "Tinos Rtl CF"),
        ("Calibri", "Celeborn Rtl CF", "Celeborn Rtl CF"),
        ("Courier New", "Curunir Rtl CF", "Curunir Rtl CF"),
        ("Tahoma", "Tulkas CF", "Tulkas CF"),
        ("Segoe UI", "Sindar CF", "Sindar CF"),
        ("Traditional Arabic", "Scheherazade New", "Tinos Rtl CF"),
        ("Jameel Noori Nastaleeq", "Noto Nastaliq Urdu", "Arimo Rtl CF"),
        ("David", "Arimo Rtl CF", "David Libre"),
        ("FrankRuehl", "Arimo Rtl CF", "Frank Ruhl Libre"),
    ] {
        // With spaces, digits and signs, which belong to the words that they stand between.
        assert_eq!(of(font, "قال (محمد)، 123: نعم."), arabic, "{font}");
        assert_eq!(of(font, "שלום (עולם), 123: כן."), hebrew, "{font}");
    }
    // Letters with serifs for those with serifs, and digits as in other text in the font.
    assert_eq!(of("Cambria", "محمد"), "Tinos Rtl CF");
    assert_eq!(of("Microsoft Sans Serif", "محمد"), "Arimo Rtl CF");
    assert_eq!(of("Verdana", "محمد123"), "Arimo Rtl CF, Varda CF");
    // The slanted one has no such letters.
    assert_eq!(families(&right(&rtl("Segoe UI", "<w:iCs/>", "محمد"))), ["Sindar CF"]);
    // This one has the letters of the Qur'an and nothing else.
    assert_eq!(of("KFGQPC Uthmanic Script HAFS", "بِسۡمِ ٱللَّهِ"), "DigitalKhatt New Madina");
    // A font that is here gives what it has.
    assert_eq!(of("Amiri", "قال (محمد)، 123: نعم."), "Amiri");
    assert_eq!(of("Amiri", "שלום כן"), "Arimo Rtl CF, Amiri, Arimo Rtl CF");
}

/// A line separator is in few fonts. One of those for Arabic would make its line higher.
#[test]
fn rl02_fonts_for_arabic_do_not_stand_in_for_other_signs() {
    assert_eq!(families("<w:p><w:r><w:t>a\u{2028}</w:t></w:r></w:p>"), ["Liberation Sans", "Sindar CF"]);
}

/// Widths in 1/2048 em that Arial 7.06, Times New Roman 7.12, Calibri 6.27 and Courier New 6.95 have, as the
/// Compatifont project measured them.
#[test]
fn rl03_arabic_and_hebrew_take_the_space_they_have_in_word() {
    let of = |font: &str, text: &str| width(&right(&rtl(font, "<w:szCs w:val=\"200\"/>", text)));
    for (font, text, units) in [
        ("Arial", "ا", 424.0),
        ("Arial", "ه ٣،", 578.0 + 569.0 + 1077.0 + 653.0),
        ("Arial", "ש", 1422.0),
        ("Times New Roman", "ه ٣،", 578.0 + 512.0 + 1077.0 + 653.0),
        ("Times New Roman", "ש", 1250.0),
        ("Calibri", "ه ٣", 1316.0 + 463.0 + 1040.0),
        ("Calibri", "ש", 1420.0),
        ("Courier New", "ه ٣ש", 4.0 * 1229.0),
    ] {
        near(of(font, text), 100.0 * units / 2048.0);
    }
}

#[test]
fn rl04_letters_join_across_a_change_of_colour() {
    let plain = glyphs(&right(&rtl("Arial", "", "محمد")));
    let red = "<w:color w:val=\"FF0000\"/>";
    let parts = [rtl("Arial", "", "م"), rtl("Arial", red, "ح"), rtl("Arial", "", "مد")].concat();
    assert_eq!(glyphs(&right(&parts)), plain);
}

#[test]
fn rl04_letters_join_across_a_change_of_weight() {
    let (plain, bold) = (glyphs(&right(&rtl("Arial", "", "محمد"))), glyphs(&right(&rtl("Arial", "<w:bCs/>", "محمد"))));
    let parts = [rtl("Arial", "", "م"), rtl("Arial", "<w:bCs/>", "حمد")].concat();
    let all = glyphs(&right(&parts));
    assert_eq!((all[0], &all[1..]), (plain[0], &bold[1..]));
}

#[test]
fn rl04_the_nearest_letter_decides() {
    // A dal does not join what follows it, but the meem after it does.
    let plain = glyphs(&right(&rtl("Arial", "", "دمحم")));
    let red = "<w:color w:val=\"FF0000\"/>";
    let parts = [rtl("Arial", "", "دم"), rtl("Arial", red, "حم")].concat();
    assert_eq!(glyphs(&right(&parts)), plain);
}

#[test]
fn rl04_nothing_joins_across_what_stands_between() {
    let alone = glyphs(&right(&rtl("Arial", "", "م")))[0];
    let red = "<w:color w:val=\"FF0000\"/>";
    let space = [rtl("Arial", "", "م"), rtl("Arial", red, " م")].concat();
    let tab = [rtl("Arial", "", "م"), "<w:r><w:tab/></w:r>".into(), rtl("Arial", red, "م")].concat();
    let line = tab.replace("<w:tab/>", "<w:br/>");
    for body in [space, tab, line] {
        let all = glyphs(&right(&body));
        assert_eq!((all[0], all[all.len() - 1]), (alone, alone), "{body}");
    }
    // Nor does the label of a list, not even without a space after it.
    let fonts = "<w:rPr><w:rFonts w:cs=\"Arial\"/><w:rtl/></w:rPr>";
    let level = format!(
        "<w:lvl w:ilvl=\"0\"><w:numFmt w:val=\"bullet\"/><w:suff w:val=\"nothing\"/><w:lvlText w:val=\"م\"/>{fonts}</w:lvl>"
    );
    let list = format!(
        "<w:numbering><w:abstractNum w:abstractNumId=\"0\">{level}</w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num></w:numbering>"
    );
    let place = "<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr><w:bidi/>";
    let item = format!("<w:p><w:pPr>{place}</w:pPr>{}</w:p>", rtl("Arial", "", "م"));
    assert_eq!(glyphs_in(&open_with(&[("numbering.xml", "numbering", list)], &item)), [alone, alone]);
}

#[test]
fn rl05_letters_that_join_are_kerned_whatever_the_document_says() {
    let of = |font: &str, props: &str, text: &str| width(&right(&rtl(font, props, text)));
    let size = "<w:szCs w:val=\"200\"/>";
    let kern = "<w:kern w:val=\"2\"/>";
    // Widths in the font with and without its pair for these letters: 1072 and 1262 units of 2048.
    for props in [size.to_string(), format!("{kern}{size}")] {
        near(of("Scheherazade New", &props, "وا"), 100.0 * 1072.0 / 2048.0);
    }
    near(of("Noto Sans Syriac", size, "ܪܘ"), 112.5);
    // Digits and signs beside them are not. In Arial, two times 1 would come closer to each other.
    let (word, more) = (rtl("Arial", "", "قال"), " (2011), ");
    let after = format!("<w:r><w:t xml:space=\"preserve\">{more}</w:t></w:r>");
    let apart: f32 = more.chars().map(|c| width(&p("", &c.to_string()))).sum();
    near(width(&format!("<w:p>{word}{after}</w:p>")) - width(&format!("<w:p>{word}</w:p>")), apart);
}

/// The characters of the first line from left to right.
fn order(body: &str) -> String {
    let l = lay(&open(body));
    let b = first(&l);
    let text: Vec<char> = b.para.text.chars().collect();
    let mut all: Vec<(f32, char)> = Vec::new();
    for item in b.lines[0].pieces.iter().flat_map(|p| &p.items) {
        b.each(item, |c, from, _| all.push((from, text[c.at as usize])));
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().map(|c| c.1).collect()
}

fn plain(text: &str) -> String {
    format!("<w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

/// By 17.3.2.30 of the standard, what has no direction of its own takes that of a run from right to left, and
/// numbers stay as they are.
#[test]
fn rl07_signs_run_from_right_to_left_with_their_run() {
    let left = |runs: &str| order(&format!("<w:p>{runs}</w:p>"));
    let mark = |text: &str| rtl("Arial", "", text);
    assert_eq!(left(&plain("אבג!")), "גבא!");
    assert_eq!(left(&mark("אבג!")), "!גבא");
    // With the space, the sentence goes on to the left.
    assert_eq!(left(&(plain("a ") + &mark("אב. ") + &mark("גד") + &plain(" b"))), "a דג .בא b");
    assert_eq!(order(&right(&mark("אב (xy) גד"))), "דג )xy( בא");
    // Numbers with what belongs to them.
    assert_eq!(left(&mark("אב 12.5% גד")), "דג 12.5% בא");
    assert_eq!(left(&mark("אב 1/2/2026, 3-4")), "3-4 ,1/2/2026 בא");
    assert_eq!(left(&mark("با 1/2/2026")), "1/2/2026 اب");
    assert_eq!(left(&mark("با 3-4!")), "!4-3 اب");
    // Nothing goes to the other side of a tab.
    assert_eq!(left(&(mark("אב") + "<w:r><w:rPr><w:rtl/></w:rPr><w:tab/></w:r>" + &mark("גד"))), "בא\tדג");
}

/// `w:cs` only says which font, size and weight to take.
#[test]
fn rl07_complex_formatting_does_not_turn_text_around() {
    let run = "<w:r><w:rPr><w:sz w:val=\"20\"/><w:szCs w:val=\"40\"/><w:cs/></w:rPr><w:t>אבג!</w:t></w:r>";
    assert_eq!(order(&format!("<w:p>{run}</w:p>")), "גבא!");
    let size = |more: &str| {
        let run = format!("<w:r><w:rPr><w:sz w:val=\"20\"/><w:szCs w:val=\"40\"/>{more}</w:rPr><w:t>12</w:t></w:r>");
        width(&format!("<w:p>{run}</w:p>"))
    };
    near(size("<w:cs/>"), 2.0 * size(""));
    near(size("<w:rtl/>"), 2.0 * size(""));
}
