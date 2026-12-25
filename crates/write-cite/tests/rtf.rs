//! Rich text in the form that Zotero keeps with a citation.
use write_cite::{Looks, Run, from_rtf, to_rtf};

fn run(text: &str, looks: Looks) -> Run {
    Run { text: text.into(), looks, display: None }
}

/// All but the first two are as Zotero wrote them into documents.
#[test]
fn rich_text_is_written_and_read_as_zotero_does() {
    let (plain, italic) = (Looks::default(), Looks { italic: true, ..Looks::default() });
    let raised = Looks { raised: true, ..Looks::default() };
    for (rtf, runs) in [
        ("", vec![]),
        ("(Smith, 2020)", vec![run("(Smith, 2020)", plain)]),
        (
            r"Reistad, {\i{}Skuespillerkunst}, 62\uc0\u8211{}63.",
            vec![run("Reistad, ", plain), run("Skuespillerkunst", italic), run(", 62–63.", plain)],
        ),
        (r"\super 1\nosupersub{}", vec![run("1", raised)]),
        (r"{\i{}A \{b\} \\ c}", vec![run(r"A {b} \ c", italic)]),
        (r"\uc0\u55357{}\uc0\u56832{}", vec![run("😀", plain)]),
    ] {
        assert_eq!(to_rtf(&runs), rtf);
        assert_eq!(from_rtf(rtf), runs, "{rtf}");
    }
}

#[test]
fn rich_text_of_other_programs_is_read_too() {
    let both = Looks { italic: true, bold: true, ..Looks::default() };
    let bold = Looks { bold: true, ..Looks::default() };
    assert_eq!(
        from_rtf(r"{\rtf {\b one {\i two} three\b0  four}}"),
        [run("one ", bold), run("two", both), run(" three", bold), run(" four", Looks::default())]
    );
    // A sign with a stand-in for programs that don't know it, a byte, a tab and a hard blank.
    assert_eq!(from_rtf("\\u8211-\\'e9\\tab x\\~y\\\r\n{\\*\\none z}"), [run("–é\tx\u{a0}y\n", Looks::default())]);
    for broken in ["{\\i{}open", "}} a", "\\", "\\u", "\\u99999999999999999999 x", "\\'zz", "{{{{"] {
        from_rtf(broken);
    }
}
