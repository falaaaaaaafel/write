//! Rich text as Zotero gives it to programs that it talks with over HTTP.
use write_cite::{Display, Looks, Run, entries_from_html, from_html, to_html};

fn run(text: &str, looks: Looks) -> Run {
    Run { text: text.into(), looks, display: None }
}

fn plain(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

#[test]
fn looks_and_signs_go_both_ways() {
    let (none, italic) = (Looks::default(), Looks { italic: true, ..Looks::default() });
    let both = Looks { bold: true, italic: true, ..Looks::default() };
    let small = Looks { small_caps: true, ..Looks::default() };
    let runs = [
        run("See Doe & Roe <1999>, ", none),
        run("A Book", italic),
        run(" 2", both),
        run("Doe", small),
        run("3", Looks { raised: true, ..none }),
        run("2", Looks { lowered: true, ..none }),
        run("u", Looks { underline: true, ..none }),
    ];
    let html = to_html(&runs);
    assert_eq!(
        html,
        "See Doe &#38; Roe &#60;1999&#62;, <i>A Book</i><i><b> 2</b></i><span style=\"font-variant:small-caps;\">Doe\
         </span><sup>3</sup><sub>2</sub><span style=\"text-decoration:underline;\">u</span>"
    );
    assert_eq!(from_html(&html), runs);
}

#[test]
fn what_is_not_a_look_is_left_out() {
    let got = from_html(
        "<div class='delayed-zotero-citation-updates'>(<em>Doe</em>&nbsp;&amp; <a href=\"x\">Roe</a>, \
         <i>in <span style=\"font-style:normal;\">Rome</span></i> &#8220;x&#x201D; &unknown; 1 < 2)</div>",
    );
    assert_eq!(plain(&got), "(Doe\u{a0}& Roe, in Rome \u{201c}x\u{201d} &unknown; 1 < 2)");
    let slanted: Vec<&str> = got.iter().filter(|r| r.looks.italic).map(|r| r.text.as_str()).collect();
    assert_eq!(slanted, ["Doe", "in "]);
}

#[test]
fn a_list_has_its_entries_and_their_parts() {
    let html = "<div class=\"csl-bib-body\">\n  <div class=\"csl-entry\">\n    <div class=\"csl-left-margin\">[1]</div>\
                <div class=\"csl-right-inline\">Doe, <i>One</i>.</div>\n   </div>\n  <div class=\"csl-entry\">Roe, Two.\
                </div>\n</div>";
    let got = entries_from_html(html);
    let texts: Vec<String> = got.iter().map(|e| plain(e)).collect();
    assert_eq!(texts, ["[1]Doe, One.", "Roe, Two."]);
    let parts: Vec<_> = got[0].iter().map(|r| r.display).collect();
    let inline = Some(Display::RightInline);
    assert_eq!(parts, [Some(Display::LeftMargin), inline, inline, inline]);
    assert!(got[1].iter().all(|r| r.display.is_none()));
}

#[test]
fn broken_text_is_no_trouble() {
    for html in ["", "<", "<i", "<i>a", "</i>b", "&", "&#;", "&#x110000;", "<div class=\"csl-entry\">", "a<br/>b<!-- c"]
    {
        let _ = (from_html(html), entries_from_html(html));
    }
    assert_eq!(plain(&from_html("<i>a")), "a");
}
