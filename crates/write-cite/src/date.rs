//! How dates are written.
use crate::item::{Date, Day};
use crate::style::El;
use crate::tok::{Part, Toks, Wrap, raised};
use crate::writer::{Seen, Writer, affix, dress, letters};

/// A part of a date, with what the style and the language say about it.
struct Shown {
    name: String,
    e: El,
}

fn value(d: &Day, name: &str) -> i32 {
    match name {
        "year" => d.year,
        "month" => d.month as i32,
        _ => d.day as i32,
    }
}

impl<'a> Writer<'a> {
    pub fn date(&mut self, e: &'a El) -> (Toks, Seen) {
        let Some(name) = e.get("variable") else { return Default::default() };
        if self.is_done(name) {
            return (Toks::default(), Seen::NOTHING);
        }
        let Some(date) = self.job.item.date(name) else { return (Toks::default(), Seen::NOTHING) };
        self.note_use(name);
        if self.job.key.is_some() {
            return (Toks::text(self.date_key(e, &date)), Seen::FOUND);
        }
        if let Some(said) = &date.said {
            let mut t = crate::tok::rich(said);
            self.add_letter(&mut t);
            return (affix(dress(t, e), e), Seen::FOUND);
        }
        let (parts, by) = self.parts(e);
        let parts: Vec<Shown> = parts.into_iter().filter(|p| self.is_there(&date, &p.name)).collect();
        if parts.is_empty() {
            return (Toks::default(), Seen::NOTHING);
        }
        let to = date.to.filter(|t| parts.iter().any(|p| value(t, &p.name) != value(&date.from, &p.name)));
        let t = match to {
            None => self.days(&parts, &date.from, &by, false),
            Some(to) => self.span(&parts, &date.from, &to, &by),
        };
        let t = match e.get("text-case") {
            Some(case) => crate::case::turn(t, case, &self.job.locale.language, self.is_english()),
            None => t,
        };
        let found = !t.is_empty();
        (affix(dress(t, e), e), if found { Seen::FOUND } else { Seen::NOTHING })
    }

    fn is_there(&self, d: &Date, name: &str) -> bool {
        match name {
            "year" => true,
            "month" => d.from.month > 0 || d.to.is_some_and(|t| t.month > 0),
            _ => (d.from.day > 0 && d.from.month > 0) || d.to.is_some_and(|t| t.day > 0),
        }
    }

    /// The parts of a date that the style asks for, in their order, and what stands between them.
    fn parts(&self, e: &El) -> (Vec<Shown>, String) {
        let own = |k: &El| Some(Shown { name: k.get("name")?.to_string(), e: k.clone() });
        let Some(form) = e.get("form") else {
            return (e.all("date-part").filter_map(own).collect(), e.get("delimiter").unwrap_or("").to_string());
        };
        let Some(usual) = self.job.locale.dates.get(form) else { return Default::default() };
        let wanted: &[&str] = match e.get("date-parts") {
            Some("year") => &["year"],
            Some("year-month") => &["year", "month"],
            _ => &["year", "month", "day"],
        };
        let mut out: Vec<Shown> = usual.all("date-part").filter_map(own).collect();
        out.retain(|p| wanted.contains(&p.name.as_str()));
        for p in &mut out {
            for k in e.all("date-part").filter(|k| k.get("name") == Some(&p.name)) {
                for (n, v) in k.attrs.iter().filter(|(n, _)| n != "name" && n != "prefix" && n != "suffix") {
                    match p.e.attrs.iter_mut().find(|(o, _)| o == n) {
                        Some(o) => o.1 = v.clone(),
                        None => p.e.attrs.push((n.clone(), v.clone())),
                    }
                }
            }
        }
        (out, usual.get("delimiter").unwrap_or("").to_string())
    }

    /// Writes these parts of a day. Without `end`, the last of them has nothing after it.
    fn days(&mut self, parts: &[Shown], d: &Day, by: &str, open: bool) -> Toks {
        let mut all: Vec<Toks> = Vec::new();
        let last = parts.iter().rposition(|p| value(d, &p.name) != 0 || p.name == "year");
        for (n, p) in parts.iter().enumerate() {
            let t = self.day_part(p, d);
            let mut e = p.e.clone();
            if open && Some(n) == last {
                e.attrs.retain(|(n, _)| n != "suffix");
            }
            all.push(affix(dress(t, &e), &e));
        }
        Toks::join(all, by)
    }

    /// Writes from one day to another. What is the same in both is written once.
    fn span(&mut self, parts: &[Shown], from: &Day, to: &Day, by: &str) -> Toks {
        let differs = |p: &Shown| value(from, &p.name) != value(to, &p.name);
        let rank = |p: &Shown| ["year", "month", "day"].iter().position(|n| *n == p.name).unwrap_or(2);
        let Some(largest) = parts.iter().filter(|p| differs(p)).min_by_key(|p| rank(p)) else {
            return self.days(parts, from, by, false);
        };
        let dash = largest.e.get("range-delimiter").unwrap_or("–").to_string();
        let top = rank(largest);
        // The parts that are written twice: the largest that differs, and all that are smaller.
        let twice: Vec<usize> = (0..parts.len()).filter(|n| rank(&parts[*n]) >= top).collect();
        let (a, z) = (twice[0], twice[twice.len() - 1] + 1);
        let mut out = Vec::new();
        out.push(self.days(&parts[..a], from, by, false));
        let mut middle = self.days(&parts[a..z], from, by, true);
        middle.push(Toks::text(dash));
        middle.push(self.days(&parts[a..z], to, by, false));
        out.push(middle);
        out.push(self.days(&parts[z..], from, by, false));
        Toks::join(out, by)
    }

    fn day_part(&mut self, p: &Shown, d: &Day) -> Toks {
        let l = self.job.locale;
        let form = p.e.get("form");
        let t = match p.name.as_str() {
            // A range that is still going on ends in no year.
            "year" if d.year == 0 => return Toks::default(),
            "year" => {
                let mut t = Toks::text(match (form, d.year) {
                    (Some("short"), y) if y >= 1000 => format!("{:02}", y % 100),
                    (_, y) if y < 0 => format!("{}{}", -y, l.word("bc", "long", false).unwrap_or("BC")),
                    (_, y) if y < 1000 => format!("{y}{}", l.word("ad", "long", false).unwrap_or("AD")),
                    (_, y) => y.to_string(),
                });
                self.add_letter(&mut t);
                t.wrap(Wrap::Part(Part::Year))
            }
            "month" if d.month == 0 => return Toks::default(),
            "month" if d.month > 12 => {
                let name = format!("season-{:02}", d.month - 12);
                Toks::text(l.word(&name, form.unwrap_or("long"), false).unwrap_or(""))
            }
            "month" => match form.unwrap_or("long") {
                "numeric" => Toks::text(d.month.to_string()),
                "numeric-leading-zeros" => Toks::text(format!("{:02}", d.month)),
                f => {
                    let word = l.word(&format!("month-{:02}", d.month), f, false).unwrap_or("");
                    Toks::text(if p.e.is_on("strip-periods") { word.replace('.', "") } else { word.to_string() })
                }
            },
            _ if d.day == 0 => return Toks::default(),
            _ => raised(&match form.unwrap_or("numeric") {
                "numeric-leading-zeros" => format!("{:02}", d.day),
                "ordinal" if d.day == 1 || !l.first_day_only => {
                    let gender = l.gender(&format!("month-{:02}", d.month));
                    format!("{}{}", d.day, l.ordinal(u64::from(d.day), gender))
                }
                _ => d.day.to_string(),
            }),
        };
        match p.e.get("text-case") {
            Some(case) => crate::case::turn(t, case, &l.language, true),
            None => t,
        }
    }

    /// Puts the letter that keeps two sources of a year apart after the first year, unless the style has a place for it.
    fn add_letter(&mut self, t: &mut Toks) {
        let Some(n) = self.job.apart.letter.filter(|_| !self.lettered && !self.job.letter_placed) else { return };
        self.lettered = true;
        t.push(Toks::text(letters(n)).wrap(Wrap::Part(Part::Letter)));
    }

    /// A date as text that sorts by time, with only the parts that the style writes.
    fn date_key(&self, e: &El, date: &Date) -> String {
        if let Some(said) = &date.said {
            return said.clone();
        }
        let (parts, _) = self.parts(e);
        let shows = |n: &str| parts.iter().any(|p| p.name == n);
        day_key(date, shows("month"), shows("day"))
    }
}

/// A date as text that sorts by time.
pub(crate) fn day_key(date: &Date, month: bool, day: bool) -> String {
    let one = |d: &Day| {
        // No month sorts before any, and the seasons are left out.
        let m = if month && d.month <= 12 { d.month } else { 0 };
        format!("{:05}{m:02}{:02}", d.year + 20000, if day { d.day } else { 0 })
    };
    date.to.iter().fold(one(&date.from), |s, t| s + "-" + &one(t))
}
