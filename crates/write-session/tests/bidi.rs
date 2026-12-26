//! Writing text that runs from right to left.
mod util;
use util::*;
use write_doc::{CharChange, LinkGoal, ParaChange, Pos, Selection, format::Align, lists::ListKind};
use write_session::{Motion, Query, Session};

fn typed(s: &mut Session, text: &str) {
    text.chars().for_each(|c| s.input(&c.to_string()).unwrap());
}

/// The text of the file with only what it says about directions: `{` and `}` around what runs from right to left, and
/// `>` before a paragraph that does.
fn ways(s: &Session) -> String {
    let mut out = String::new();
    for p in s.snapshot().body().paras() {
        if !out.is_empty() {
            out.push('/');
        }
        if p.props.has("bidi") {
            out.push('>');
        }
        for (at, r) in p.spans() {
            let text: String = p.text.chars().skip(at).take(r.len).collect();
            out += &if r.props.has("rtl") { format!("{{{text}}}") } else { text };
        }
    }
    out.replace("}{", "")
}

fn all(s: &mut Session) {
    s.go(Motion::Start, false);
    s.go(Motion::End, true);
}

#[test]
fn rl09_typed_text_says_which_way_it_runs() {
    let mut s = open(&p("Kata "));
    s.go(Motion::End, false);
    typed(&mut s, "قال محمد (ص): نعم");
    // Spaces and signs go along with the words around them, but not the last ones.
    assert_eq!(ways(&s), "Kata {قال محمد (ص): نعم}");
    typed(&mut s, " ya");
    assert_eq!(ways(&s), "Kata {قال محمد (ص): نعم} ya");
    typed(&mut s, ", אבג 12, 3.5% דה.");
    assert_eq!(ways(&s), "Kata {قال محمد (ص): نعم} ya, {אבג 12, 3.5% דה}.");
    // Saved the way Word does it.
    let xml = saved(&s);
    assert!(xml.contains("<r><rPr><rtl/><lang bidi=\"ar-SA\"/></rPr><t>قال محمد"), "{xml}");
    assert!(xml.contains("<rtl/><lang bidi=\"he-IL\"/>"), "{xml}");
}

#[test]
fn rl09_text_typed_in_between_turns_what_is_beside_it() {
    let mut s = open(&p("a  b"));
    select(&mut s, (0, 2), (0, 2));
    typed(&mut s, "א");
    assert_eq!(ways(&s), "a {א} b");
    typed(&mut s, " ב");
    assert_eq!(ways(&s), "a {א ב} b");
    // Without one of the two the space belongs to the text around it.
    s.erase(Motion::Left).unwrap();
    typed(&mut s, "c");
    assert_eq!(ways(&s), "a {א} c b");
}

#[test]
fn rl09_what_somebody_made_run_otherwise_stays() {
    let run =
        |props: &str, text: &str| format!("<w:r><w:rPr>{props}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>");
    let mark = "<w:rtl/>";
    // Word says so of the full stop that was typed with an Arabic keyboard.
    let mut s = open(&format!("<w:p>{}{}</w:p>", run("", "Kata "), run(mark, "قال.")));
    s.go(Motion::End, false);
    typed(&mut s, " ya");
    assert_eq!(ways(&s), "Kata {قال.} ya");
}

/// Other programs write Arabic without a word about its direction. Word gives such letters another size and weight than
/// marked ones, so a letter in the midst of them goes along.
#[test]
fn rl09_letters_among_unmarked_ones_stay_like_them() {
    let run = "<w:r><w:rPr><w:b/><w:sz w:val=\"40\"/></w:rPr><w:t>قا</w:t></w:r>";
    let mut s = open(&format!("<w:p>{run}</w:p>"));
    s.go(Motion::End, false);
    typed(&mut s, "ل نعم.");
    assert_eq!(saved(&s), "<p><r><rPr><b/><sz val=\"40\"/></rPr><t>قال نعم.</t></r></p>");
    // In a paragraph of its own it says so, and what was set by hand goes along.
    s.enter().unwrap();
    typed(&mut s, "لا");
    let xml = saved(&s);
    assert!(xml.contains("<b/><bCs/><sz val=\"40\"/><szCs val=\"40\"/><rtl/>"), "{xml}");
}

#[test]
fn rl09_typing_goes_on_like_the_letters_before_it() {
    let mut s = open("<w:p><w:r><w:rPr><w:b/><w:bCs/><w:rtl/></w:rPr><w:t>قال</w:t></w:r></w:p>");
    s.go(Motion::End, false);
    typed(&mut s, "x");
    assert_eq!(ways(&s), "{قال}x");
    assert!(saved(&s).ends_with("<r><rPr><b/><bCs/></rPr><t>x</t></r></p>"), "{}", saved(&s));
}

/// An Arabic text can be in any language that has these letters.
#[test]
fn rl09_a_language_with_these_letters_stays() {
    let of = |lang: &str, text: &str| {
        let rpr = format!("<w:rPr><w:lang w:bidi=\"{lang}\"/></w:rPr>");
        let mut s = open(&format!("<w:p><w:r>{rpr}<w:t>a</w:t></w:r></w:p>"));
        s.go(Motion::End, false);
        typed(&mut s, text);
        let xml = saved(&s);
        let tag = xml.rsplit("bidi=\"").next().unwrap();
        tag[..tag.find('"').unwrap()].to_string()
    };
    assert_eq!(of("fa-IR", "قال"), "fa-IR");
    assert_eq!(of("ur-PK", "قال"), "ur-PK");
    assert_eq!(of("he-IL", "قال"), "ar-SA");
    assert_eq!(of("ar-SA", "אב"), "he-IL");
    assert_eq!(of("ar-SA", "ދި"), "dv-MV");
    assert_eq!(of("ar-SA", "ܫܠ"), "syr-SY");
}

#[test]
fn rl09_replaced_text_says_it_too() {
    let run =
        |props: &str, text: &str| format!("<w:r><w:rPr>{props}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>");
    let replaced = |body: &str, from: &str, to: &str| {
        let mut s = open(body);
        s.replace_all(&Query { text: from.into(), ..Query::default() }, to).unwrap();
        ways(&s)
    };
    let body = format!("<w:p>{}{}</w:p>", run("", "Kata "), run("<w:rtl/>", "قال محمد نعم"));
    assert_eq!(replaced(&body, "محمد", "علي"), "Kata {قال علي نعم}");
    assert_eq!(replaced(&body, "محمد", "12"), "Kata {قال 12 نعم}");
    // Signs that stand between two ways go with the paragraph then.
    assert_eq!(replaced(&body, "محمد", "ya"), "Kata {قال} ya {نعم}");
    assert_eq!(replaced(&body, "نعم", "ya"), "Kata {قال محمد} ya");
    assert_eq!(replaced(&p("satu, dua (tiga)"), "tiga", "قال"), "satu, dua ({قال})");
    assert_eq!(replaced(&p("satu, dua"), "dua", "tiga"), "satu, tiga");
}

#[test]
fn rl09_the_words_of_a_link_say_it_too() {
    let link = LinkGoal::Address("https://example.org".into());
    let mut s = open(&p("Kata "));
    s.go(Motion::End, false);
    s.set_link(&link, Some("قال")).unwrap();
    assert_eq!(ways(&s).replace(write_doc::model::OBJECT, ""), "Kata {قال}");
}

/// The number of an item in a list goes by the end of its paragraph, which goes by the paragraph.
#[test]
fn rl09_the_number_of_an_item_does_not_run_like_the_text_before_it() {
    let marks = |s: &Session| s.snapshot().body().paras().iter().map(|p| p.mark().has("rtl")).collect::<Vec<_>>();
    let mut s = open(&p("a "));
    s.toggle_list(&ListKind::Outline(0)).unwrap();
    s.go(Motion::End, false);
    typed(&mut s, "قال");
    s.enter().unwrap();
    assert_eq!(marks(&s), [false, false]);
    typed(&mut s, "b");
    s.enter().unwrap();
    s.paste_text("قال b\nb قال\nc").unwrap();
    assert_eq!(marks(&s)[2..], [true, false, false], "{}", saved(&s));
    s.enter().unwrap();
    typed(&mut s, "قال b");
    s.enter().unwrap();
    assert_eq!(marks(&s)[5..], [true, true]);
}

#[test]
fn rl09_pasted_text_and_line_breaks_say_it_too() {
    let mut s = open(&p("Kata "));
    s.go(Motion::End, false);
    s.paste_text("قال (نعم)\nya قال").unwrap();
    assert_eq!(ways(&s), "Kata {قال (نعم)}/ya {قال}");
    let mut s = open(&p(""));
    typed(&mut s, "قا");
    s.line_break().unwrap();
    typed(&mut s, "لا");
    assert_eq!(ways(&s), ">{قا\nلا}");
}

#[test]
fn rl09_text_put_in_place_of_other_text_says_it_too() {
    let mut s = open(&p("satu dua tiga"));
    select(&mut s, (0, 5), (0, 8));
    typed(&mut s, "اثنان");
    assert_eq!(ways(&s), "satu {اثنان} tiga");
    select(&mut s, (0, 5), (0, 10));
    typed(&mut s, "dua");
    assert_eq!(ways(&s), "satu dua tiga");
}

#[test]
fn rl10_the_first_letter_turns_an_empty_paragraph() {
    let mut s = open(&p(""));
    typed(&mut s, "12 ");
    assert_eq!(ways(&s), "12 ");
    typed(&mut s, "ق");
    assert_eq!(ways(&s), ">{12 ق}");
    typed(&mut s, "ال");
    assert_eq!(ways(&s), ">{12 قال}");
    // The next one goes on in the same direction until a letter says otherwise.
    s.enter().unwrap();
    assert_eq!(ways(&s), ">{12 قال}/>");
    typed(&mut s, "ya");
    assert_eq!(ways(&s), ">{12 قال}/ya");
}

#[test]
fn rl10_one_undo_takes_the_turn_back() {
    let mut s = open(&p(""));
    typed(&mut s, "ق");
    assert_eq!(ways(&s), ">{ق}");
    s.undo().unwrap();
    assert_eq!(ways(&s), "{ق}");
    // It does not come again by itself.
    typed(&mut s, "ال");
    assert_eq!(ways(&s), "{قال}");
}

/// A wrong key at the beginning is no choice.
#[test]
fn rl10_after_the_first_letter_is_taken_back_the_next_decides() {
    let mut s = open(&p(""));
    typed(&mut s, "ي");
    assert_eq!(ways(&s), ">{ي}");
    s.erase(Motion::Left).unwrap();
    typed(&mut s, "ya");
    assert_eq!(ways(&s), "ya");
    s.erase(Motion::WordLeft).unwrap();
    typed(&mut s, "قال");
    assert_eq!(ways(&s), ">{قال}");
}

/// Signs that only Arabic has decide like its letters.
#[test]
fn rl10_arabic_signs_decide_too() {
    for (text, want) in [
        ("﴿قا", ">{﴿قا}"),
        ("﴿", ">{﴿}"),
        ("،", ">{،}"),
        ("؟", ">{؟}"),
        ("12", "12"),
        ("٣", "٣"),
        ("%", "%"),
        ("(", "("),
        ("«a", "«a"),
        ("«ق", ">{«ق}"),
    ] {
        let mut s = open(&p(""));
        typed(&mut s, text);
        assert_eq!(ways(&s), want, "{text}");
    }
}

/// What was in a paragraph before anybody typed in it decides about it, also when that is a number.
#[test]
fn rl10_a_paragraph_that_was_not_empty_never_turns() {
    for (at, want) in [(0, "{ق25.000}"), (6, "25.000{ق}")] {
        let mut s = open(&p("25.000"));
        select(&mut s, (0, at), (0, at));
        typed(&mut s, "ق");
        assert_eq!(ways(&s), want);
        let mut s = open(&p("25.000"));
        select(&mut s, (0, at), (0, at));
        s.paste_text("ق").unwrap();
        assert_eq!(ways(&s), want);
    }
    // The same when the caret went away and came back.
    let mut s = open(&p(""));
    typed(&mut s, "12 ");
    s.go(Motion::Left, false);
    s.go(Motion::Right, false);
    typed(&mut s, "ق");
    assert_eq!(ways(&s), "12 {ق}");
    // Text typed over all of it is new.
    let mut s = open(&p("25.000"));
    all(&mut s);
    typed(&mut s, "ق");
    assert_eq!(ways(&s), ">{ق}");
}

/// Text at one side stands where its lines begin after a turn, as in Word. What was at the other side does not jump
/// away from under the caret.
#[test]
fn rl10_a_turn_puts_the_text_where_its_lines_begin() {
    let align = |s: &Session| s.look().para(|f| f.align).unwrap();
    for from in [Align::Left, Align::Right] {
        let mut s = open(&p(""));
        s.format_paras(&[ParaChange::Align(from)]).unwrap();
        typed(&mut s, "ق");
        assert_eq!((ways(&s).as_str(), align(&s)), (">{ق}", Align::Right));
        // Files say of this side what they say of the left one in other text, which is nothing.
        assert!(!saved(&s).contains("jc"), "{}", saved(&s));
        s.format_paras(&[ParaChange::FromRight(false)]).unwrap();
        assert_eq!(align(&s), Align::Left);
        s.format_paras(&[ParaChange::Align(Align::Right)]).unwrap();
        s.format_paras(&[ParaChange::FromRight(true)]).unwrap();
        assert_eq!(align(&s), Align::Right);
    }
    for stays in [Align::Center, Align::Justify] {
        let mut s = open(&p(""));
        s.format_paras(&[ParaChange::Align(stays)]).unwrap();
        typed(&mut s, "ق");
        assert_eq!((ways(&s).as_str(), align(&s)), (">{ق}", stays));
    }
}

#[test]
fn rl10_a_paragraph_with_letters_never_turns() {
    let mut s = open(&p("a"));
    typed(&mut s, "ق");
    assert_eq!(ways(&s), "{ق}a");
    s.go(Motion::End, false);
    typed(&mut s, " قال");
    assert_eq!(ways(&s), "{ق}a {قال}");
}

#[test]
fn the_keys_for_erasing_go_by_the_text() {
    let body = "<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t>אב גד</w:t></w:r></w:p>";
    let mut s = open(body);
    select(&mut s, (0, 2), (0, 2));
    s.erase(Motion::Left).unwrap();
    assert_eq!(see(&s), "א| גד");
    s.erase(Motion::Right).unwrap();
    assert_eq!(see(&s), "א|גד");
    s.erase(Motion::WordRight).unwrap();
    assert_eq!(see(&s), "א|");
    s.erase(Motion::WordLeft).unwrap();
    assert_eq!(see(&s), "|");
}

#[test]
fn an_arrow_leaves_a_selection_on_its_own_side() {
    let mut s = open("<w:p><w:pPr><w:bidi/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:t>אבגד</w:t></w:r></w:p>");
    select(&mut s, (0, 1), (0, 3));
    s.go(Motion::Left, false);
    assert_eq!(see(&s), "אבג|ד");
    select(&mut s, (0, 1), (0, 3));
    s.go(Motion::Right, false);
    assert_eq!(see(&s), "א|בגד");
}

#[test]
fn backspace_takes_one_sign_for_a_vowel_and_delete_the_letter() {
    let body = "<w:p><w:r><w:rPr><w:rtl/></w:rPr><w:t>بِّم</w:t></w:r></w:p>";
    let mut s = open(body);
    s.go(Motion::Right, false);
    assert_eq!(s.selection().head.at, 3);
    s.erase(Motion::Left).unwrap();
    assert_eq!(see(&s).chars().count(), 4);
    s.erase(Motion::Left).unwrap();
    assert_eq!(see(&s), "ب|م");
    s.erase(Motion::Left).unwrap();
    assert_eq!(see(&s), "|م");
    let mut s = open(body);
    s.erase(Motion::Right).unwrap();
    assert_eq!(see(&s), "|م");
    // In other text a letter goes as a whole.
    let mut s = open(&p("e\u{301}x"));
    s.go(Motion::Right, false);
    s.erase(Motion::Left).unwrap();
    assert_eq!(see(&s), "|x");
}

#[test]
fn the_buttons_for_the_direction() {
    let mut s = open(&[p("Satu, dua!"), p("قال (نعم)."), p("")].concat());
    all(&mut s);
    s.format_paras(&[ParaChange::FromRight(true)]).unwrap();
    // Signs among Latin letters keep the font of those.
    assert_eq!(ways(&s), ">Satu, dua!/>قال (نعم)./");
    assert_eq!(s.look().para(|f| f.bidi), Some(true));
    s.undo().unwrap();
    assert!(!saved(&s).contains("bidi"), "{}", saved(&s));
    // Signs at the end go along.
    let mut s = open(&p("a"));
    typed(&mut s, "قال.");
    s.erase(Motion::Right).unwrap();
    assert_eq!(ways(&s), "{قال}.");
    s.format_paras(&[ParaChange::FromRight(true)]).unwrap();
    assert_eq!(ways(&s), ">{قال.}");
    s.format_paras(&[ParaChange::FromRight(false)]).unwrap();
    assert_eq!(ways(&s), "{قال}.");
}

/// Who says which way an empty paragraph runs gets it that way, whatever comes first.
#[test]
fn a_letter_does_not_turn_what_somebody_turned() {
    let mut s = open(&p(""));
    s.format_paras(&[ParaChange::FromRight(true)]).unwrap();
    typed(&mut s, "Write قال");
    assert_eq!(ways(&s), ">Write{ قال}");
    let mut s = open(&p(""));
    s.format_paras(&[ParaChange::FromRight(true)]).unwrap();
    s.format_paras(&[ParaChange::FromRight(false)]).unwrap();
    typed(&mut s, "قال");
    assert_eq!(ways(&s), "{قال}");
    // The same for all of those that were chosen, and for text that is pasted.
    let mut s = open(&[p(""), p(""), p(""), p("d")].concat());
    all(&mut s);
    s.format_paras(&[ParaChange::FromRight(true)]).unwrap();
    s.go(Motion::Start, false);
    typed(&mut s, "a");
    s.go(Motion::Down, false);
    typed(&mut s, "b");
    s.go(Motion::Down, false);
    s.paste_text("c").unwrap();
    assert_eq!(ways(&s), ">a/>b/>c/>d");
    // Once that is taken back, letters decide again.
    let mut s = open(&p(""));
    s.format_paras(&[ParaChange::FromRight(true)]).unwrap();
    s.undo().unwrap();
    typed(&mut s, "قال");
    assert_eq!(ways(&s), ">{قال}");
}

#[test]
fn rl10_pasted_text_with_its_look_turns_an_empty_paragraph() {
    let mut s = open(&(p("Kata قال") + &p("")));
    select(&mut s, (0, 5), (0, 8));
    let clip = s.copy().unwrap();
    select(&mut s, (1, 0), (1, 0));
    s.paste(&clip).unwrap();
    assert_eq!(ways(&s), "Kata قال/>قال");
    s.undo().unwrap();
    assert_eq!(ways(&s), "Kata قال/");
}

/// An input method shows its text before it is final. The paragraph waits for that.
#[test]
fn rl10_text_from_an_input_method_turns_the_paragraph() {
    let mut s = open(&p(""));
    s.compose("ق", 1).unwrap();
    assert_eq!(ways(&s), "{ق}");
    s.compose("قا", 2).unwrap();
    s.end_composing();
    assert_eq!(ways(&s), ">{قا}");
    s.undo().unwrap();
    assert_eq!(ways(&s), "{قا}");
}

#[test]
fn rl10_pasted_text_turns_each_paragraph() {
    let mut s = open(&p(""));
    s.paste_text("قال (نعم).\nsatu\n\nשלום").unwrap();
    assert_eq!(ways(&s), ">{قال (نعم).}/satu//>{שלום}");
    s.undo().unwrap();
    assert_eq!(ways(&s), "");
}

/// The caret stays with the letter that was typed or gone past, where the next one is elsewhere on the line.
#[test]
fn rl12_the_caret_goes_along_with_the_letters() {
    let x = |s: &Session| s.caret().unwrap().x;
    let mut s = open(&p("ab  cd"));
    select(&mut s, (0, 3), (0, 3));
    let begin = x(&s);
    let mut places = vec![];
    for c in ["א", "ב", "ג"] {
        s.input(c).unwrap();
        places.push(x(&s));
    }
    // New letters come on the left, so that is where the caret is.
    assert!(places.iter().all(|p| (p - begin).abs() < 0.1), "{begin}: {places:?}");
    s.input(" ").unwrap();
    s.input("e").unwrap();
    assert!(x(&s) > begin + 15.0);
    // Going on through the text, it comes to the word from the left and passes it from right to left.
    let mut s = open(&p("ab אב cd"));
    select(&mut s, (0, 2), (0, 2));
    let mut seen = vec![x(&s)];
    for _ in 0..4 {
        s.go(Motion::Right, false);
        seen.push(x(&s));
    }
    assert!(seen[0] < seen[1] && seen[1] < seen[2] && seen[3] < seen[2] && seen[4] > seen[2], "{seen:?}");
    assert!((seen[3] - seen[1]).abs() < 0.1, "after its last letter: {seen:?}");
    // And back: past the space it stands beside the space.
    s.go(Motion::Left, false);
    assert!(x(&s) > seen[2], "{} in {seen:?}", x(&s));
    s.go(Motion::Left, false);
    assert!((x(&s) - seen[2]).abs() < 0.1);
    // Erasing leaves it with the letter before it too.
    let mut s = open(&p("ab אבג"));
    s.go(Motion::End, false);
    let end = x(&s);
    s.erase(Motion::Left).unwrap();
    s.erase(Motion::Left).unwrap();
    let after = x(&s);
    s.input("ב").unwrap();
    assert!(after < end - 3.0 && (x(&s) - after).abs() < 0.1, "{after} and {} before {end}", x(&s));
}

/// The keys for the ends of a line and a click beside it put the caret on the outer side of the text.
#[test]
fn rl12_the_ends_of_a_line() {
    let mut s = open(&p("אבג cd אבג"));
    let x = |s: &Session| s.caret().unwrap().x;
    s.go(Motion::LineEnd, false);
    let end = x(&s);
    s.go(Motion::LineStart, false);
    let begin = x(&s);
    let c = s.caret().unwrap();
    s.go(Motion::Right, false);
    assert!(x(&s) > begin + 3.0);
    s.go(Motion::Right, true);
    assert!(end > x(&s) && x(&s) > begin);
    let y = c.top + c.height / 2.0;
    for (at, want) in [(begin - 20.0, 0), (end + 20.0, 10)] {
        s.press(0, at, y, write_session::Unit::Char, false).unwrap();
        assert_eq!(s.selection().head.at, want);
        assert!((x(&s) - if want == 0 { begin } else { end }).abs() < 0.1);
    }
    s.go(Motion::Start, false);
    assert!((x(&s) - begin).abs() < 0.1);
}

/// What the boxes show is what holds for the letters: Arabic has a font, a size and a weight of its own.
#[test]
fn the_look_of_right_to_left_text() {
    let run = |more: &str, text: &str| {
        let own = "<w:rFonts w:ascii=\"Arial\" w:hAnsi=\"Arial\" w:cs=\"Amiri\"/><w:bCs/><w:sz w:val=\"20\"/><w:szCs w:val=\"36\"/>";
        format!("<w:r><w:rPr>{own}{more}</w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
    };
    let mut s = open(&format!("<w:p>{}{}</w:p>", run("", "ya "), run("<w:rtl/>", "قال")));
    let seen = |s: &Session| {
        let l = s.look();
        (l.letter(|f| f.ascii.to_string()), l.letter(|f| f.size), l.has(write_session::Toggle::Bold))
    };
    select(&mut s, (0, 0), (0, 2));
    assert_eq!(seen(&s), (Some("Arial".into()), Some(10.0), false));
    select(&mut s, (0, 3), (0, 6));
    assert_eq!(seen(&s), (Some("Amiri".into()), Some(18.0), true));
    s.go(Motion::End, false);
    assert_eq!(seen(&s), (Some("Amiri".into()), Some(18.0), true));
    all(&mut s);
    assert_eq!(seen(&s), (None, None, false));
    // Letters that the file says nothing about have the look of other text.
    let mut s = open(&format!("<w:p>{}</w:p>", run("", "قال")));
    all(&mut s);
    assert_eq!(seen(&s), (Some("Arial".into()), Some(10.0), false));
}

/// Such text has a language of its own too, so no dictionary for other text reads it.
#[test]
fn the_language_of_right_to_left_text() {
    let mut s = open(&p("ya "));
    s.go(Motion::End, false);
    typed(&mut s, "قال");
    let lang = |s: &Session| s.look().letter(|f| f.lang.to_string());
    select(&mut s, (0, 3), (0, 6));
    assert_eq!(lang(&s).as_deref(), Some("ar-SA"));
    s.format(&CharChange::Language("fa-IR".into())).unwrap();
    assert_eq!(lang(&s).as_deref(), Some("fa-IR"));
    assert!(saved(&s).contains("<lang bidi=\"fa-IR\"/>"), "{}", saved(&s));
}

#[test]
fn a_caret_survives_a_turn() {
    let mut s = open(&p(""));
    typed(&mut s, "ق");
    let at = Pos { para: s.snapshot().body().paras()[0].id, at: 1 };
    assert_eq!(s.selection(), Selection::caret(at));
}
