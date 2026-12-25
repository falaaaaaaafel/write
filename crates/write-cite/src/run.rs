//! What comes out: pieces of text with how they look.
use crate::style::Locale;
use crate::tok::{Display, Look, Tok, Toks, Wrap};

/// How a piece of text looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Looks {
    pub italic: bool,
    pub bold: bool,
    pub small_caps: bool,
    pub underline: bool,
    pub raised: bool,
    pub lowered: bool,
}

/// A piece of text that looks the same all through.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Run {
    pub text: String,
    pub looks: Looks,
    /// Where it stands in an entry of the list, when the style has blocks.
    pub display: Option<Display>,
}

fn turn(l: Looks, look: Look, mark: bool) -> Looks {
    let mut out = l;
    match look {
        Look::Italic(on) => out.italic = if mark { !l.italic } else { on },
        Look::Oblique => out.italic = true,
        Look::Bold(on) => out.bold = if mark { !l.bold } else { on },
        Look::SmallCaps(on) => out.small_caps = if mark { !l.small_caps } else { on },
        Look::Underline(on) => out.underline = on,
        Look::Raised => (out.raised, out.lowered) = (!(mark && l.raised), false),
        Look::Lowered => (out.raised, out.lowered) = (false, !(mark && l.lowered)),
        Look::Level => (out.raised, out.lowered) = (false, false),
        Look::Light => {}
        Look::Plain => out = Looks::default(),
    }
    out
}

/// Turns the row of pieces into runs, with the quotation marks of the language.
pub(crate) fn runs(all: &Toks, locale: &Locale) -> Vec<Run> {
    let mark = |name: &str, usual: &str| locale.word(name, "long", false).unwrap_or(usual).to_string();
    let signs = [
        (mark("open-quote", "“"), mark("close-quote", "”")),
        (mark("open-inner-quote", "‘"), mark("close-inner-quote", "’")),
    ];
    let mut out: Vec<Run> = Vec::new();
    let mut looks = vec![Looks::default()];
    let mut held: Vec<Wrap> = Vec::new();
    let mut deep = 0;
    let add = |out: &mut Vec<Run>, text: &str, looks: Looks, held: &[Wrap]| {
        let display = held.iter().rev().find_map(|w| if let Wrap::Display(d) = w { Some(*d) } else { None });
        match out.last_mut().filter(|r| r.looks == looks && r.display == display) {
            Some(r) => r.text.push_str(text),
            None => out.push(Run { text: text.to_string(), looks, display }),
        }
    };
    for t in &all.0 {
        let now = *looks.last().expect("there is always one");
        match t {
            Tok::Open(w) => {
                held.push(*w);
                looks.push(match w {
                    Wrap::Look(l) => turn(now, *l, false),
                    Wrap::Mark(l) => turn(now, *l, true),
                    _ => now,
                });
                if *w == Wrap::Quoted {
                    add(&mut out, &signs[deep % 2].0, now, &held);
                    deep += 1;
                }
            }
            Tok::Close => {
                looks.pop();
                if held.last() == Some(&Wrap::Quoted) {
                    deep -= 1;
                    let now = *looks.last().expect("there is always one");
                    add(&mut out, &signs[deep % 2].1, now, &held);
                }
                held.pop();
            }
            Tok::Text(s) if s.is_empty() => {}
            Tok::Text(s) => add(&mut out, s, now, &held),
        }
    }
    // Nothing ends with a space.
    while let Some(r) = out.last_mut() {
        r.text.truncate(r.text.trim_end().len());
        if !r.text.is_empty() {
            break;
        }
        out.pop();
    }
    out
}
