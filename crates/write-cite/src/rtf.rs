//! Rich text as Zotero keeps it with a citation and with entries that the writer changed.
use crate::run::{Looks, Run};

type Switch = fn(&mut Looks) -> &mut bool;

/// The words that begin and end a look, in the order in which they stand around a text.
const LOOKS: [(Switch, &str, &str); 6] = [
    (|l| &mut l.italic, "{\\i{}", "}"),
    (|l| &mut l.bold, "{\\b{}", "}"),
    (|l| &mut l.small_caps, "{\\scaps ", "}"),
    (|l| &mut l.underline, "{\\ul{}", "}"),
    (|l| &mut l.raised, "\\super ", "\\nosupersub{}"),
    (|l| &mut l.lowered, "\\sub ", "\\nosupersub{}"),
];

/// Writes text as Zotero does, so that it finds what it would have written itself.
pub fn to_rtf(runs: &[Run]) -> String {
    let mut out = String::new();
    for r in runs {
        let on: Vec<_> = LOOKS.iter().filter(|(of, ..)| *of(&mut r.looks.clone())).collect();
        on.iter().for_each(|l| out.push_str(l.1));
        for c in r.text.chars() {
            match c {
                '\\' | '{' | '}' => out.extend(['\\', c]),
                '\t' => out.push_str("\\tab{}"),
                '\u{7f}'.. => c.encode_utf16(&mut [0; 2]).iter().for_each(|u| out += &format!("\\uc0\\u{u}{{}}")),
                _ => out.push(c),
            }
        }
        on.iter().rev().for_each(|l| out.push_str(l.2));
    }
    out
}

/// What holds inside a pair of braces.
#[derive(Clone, Copy)]
struct State {
    looks: Looks,
    /// How many signs stand in for one that older programs don't know.
    instead: usize,
    /// Something that is not for readers.
    hidden: bool,
}

/// Reads rich text. What it has beyond [`Looks`] is left out.
pub fn from_rtf(rtf: &str) -> Vec<Run> {
    let mut now = State { looks: Looks::default(), instead: 1, hidden: false };
    let (mut held, mut out) = (Vec::new(), Vec::<Run>::new());
    // The first half of a sign that takes two numbers, and how many signs are still to be skipped.
    let (mut half, mut skip) = (None, 0);
    let mut add = |c: char, s: &State| {
        if s.hidden {
            return;
        }
        match out.last_mut().filter(|r| r.looks == s.looks) {
            Some(r) => r.text.push(c),
            None => out.push(Run { text: c.into(), looks: s.looks, display: None }),
        }
    };
    let mut rest = rtf.chars().peekable();
    while let Some(c) = rest.next() {
        match c {
            '{' => {
                held.push(now);
                skip = 0;
            }
            '}' => (now, skip) = (held.pop().unwrap_or(now), 0),
            '\r' | '\n' => {}
            '\\' => {
                let Some(sign) = rest.next() else { break };
                if !sign.is_ascii_alphabetic() {
                    let said = match sign {
                        '\'' => {
                            let code: String = rest.by_ref().take(2).collect();
                            u8::from_str_radix(&code, 16).ok().map(char::from)
                        }
                        '*' => {
                            now.hidden = true;
                            None
                        }
                        '~' => Some('\u{a0}'),
                        '_' => Some('\u{2011}'),
                        '-' => Some('\u{ad}'),
                        '\r' | '\n' => Some('\n'),
                        other => Some(other),
                    };
                    match skip {
                        0 => said.into_iter().for_each(|c| add(c, &now)),
                        _ => skip -= 1,
                    }
                    continue;
                }
                let mut word = String::from(sign);
                while let Some(c) = rest.next_if(char::is_ascii_alphabetic) {
                    word.push(c);
                }
                let mut number = String::new();
                while let Some(c) = rest.next_if(|c| c.is_ascii_digit() || (*c == '-' && number.is_empty())) {
                    number.push(c);
                }
                rest.next_if_eq(&' ');
                let on = number != "0";
                match word.as_str() {
                    "i" => now.looks.italic = on,
                    "b" => now.looks.bold = on,
                    "scaps" => now.looks.small_caps = on,
                    "ul" => now.looks.underline = on,
                    "ulnone" => now.looks.underline = false,
                    "super" => (now.looks.raised, now.looks.lowered) = (on, false),
                    "sub" => (now.looks.raised, now.looks.lowered) = (false, on),
                    "nosupersub" => (now.looks.raised, now.looks.lowered) = (false, false),
                    "plain" => now.looks = Looks::default(),
                    "tab" => add('\t', &now),
                    "line" | "par" => add('\n', &now),
                    "uc" => now.instead = number.parse().unwrap_or(1),
                    "u" => {
                        skip = now.instead;
                        // Numbers past the middle are written as if they were below zero.
                        let Ok(unit) = number.parse::<i64>().map(|n| n.rem_euclid(0x10000) as u16) else { continue };
                        match char::decode_utf16(half.take().into_iter().chain([unit])).next() {
                            Some(Ok(c)) => add(c, &now),
                            _ => half = Some(unit),
                        }
                    }
                    _ => {}
                }
            }
            _ if skip > 0 => skip -= 1,
            _ => add(c, &now),
        }
    }
    out
}
