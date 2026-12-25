//! Styles and the words of a language, as the Citation Style Language has them.
use std::collections::HashMap;

/// An element of a style.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<El>,
    pub text: String,
}

/// How deep elements can stand in others, with the macros that they use, and how many there can be when each macro
/// counts anew wherever it is used. The styles that Write brings have up to 72 and 1.7 million.
const DEEPEST: usize = 200;
const MOST: usize = 5_000_000;

impl El {
    /// `None` when it goes too deep. `at` is how deep it is itself.
    fn read(n: roxmltree::Node, at: usize) -> Option<El> {
        if at > DEEPEST {
            return None;
        }
        let attrs = n.attributes().map(|a| (a.name().to_string(), a.value().to_string())).collect();
        let kids = n.children().filter(|k| k.is_element()).map(|k| El::read(k, at + 1)).collect::<Option<_>>()?;
        let text = n.children().filter_map(|k| k.is_text().then(|| k.text()).flatten()).collect();
        Some(El { name: n.tag_name().name().to_string(), attrs, kids, text })
    }

    /// How deep it goes and how many elements it has, with the macros that it uses. `None` when that never ends or is
    /// too much. `known` has the macros that were looked at, without an answer for those on the way.
    fn extent<'a>(
        &'a self,
        macros: &'a HashMap<String, El>,
        known: &mut HashMap<&'a str, Option<(usize, usize)>>,
        at: usize,
    ) -> Option<(usize, usize)> {
        let (mut deep, mut all) = (0, 1);
        let mut add = |of: (usize, usize)| (deep, all) = (of.0.max(deep), of.1 + all);
        for k in &self.kids {
            add(k.extent(macros, known, at + 1).filter(|_| at < DEEPEST)?);
        }
        if let Some((name, used)) = self.get("macro").and_then(|m| macros.get_key_value(m)) {
            if !known.contains_key(name.as_str()) {
                known.insert(name, None);
                let of = used.extent(macros, known, at + 1).filter(|_| at < DEEPEST)?;
                known.insert(name, Some(of));
            }
            add(known[name.as_str()]?);
        }
        (at + deep <= DEEPEST && all <= MOST).then_some((deep + 1, all))
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    pub fn is_on(&self, name: &str) -> bool {
        self.get(name) == Some("true")
    }

    pub fn number(&self, name: &str) -> Option<usize> {
        self.get(name)?.trim().parse().ok()
    }

    pub fn kid(&self, name: &str) -> Option<&El> {
        self.kids.iter().find(|k| k.name == name)
    }

    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a El> {
        self.kids.iter().filter(move |k| k.name == name)
    }
}

/// Why a style or a list of words cannot be used.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// It is not XML, with where it goes wrong.
    #[error("This file has no citation style that can be read. Choose one whose name ends in .csl")]
    NotXml(String),
    /// It is XML, but not a citation style.
    #[error("This file has no citation style. Choose one whose name ends in .csl")]
    NotStyle,
    /// The style only names another one that it is the same as.
    #[error("This style needs the style {0}, which Write doesn’t have")]
    NeedsParent(String),
    /// Its parts use themselves, or go deeper than any style that is meant to be used.
    #[error("The parts of this style refer to each other without end. Get the file again from where it came")]
    Endless,
    /// Documents name a style by its `id`, and this one has none.
    #[error("This style has no id, so no document can name it. Get the file again from where it came")]
    NoId,
}

fn tree(xml: &str) -> Result<El, Fault> {
    let doc = roxmltree::Document::parse(xml.trim_start_matches('\u{feff}').trim())
        .map_err(|e| Fault::NotXml(e.to_string()))?;
    El::read(doc.root_element(), 0).ok_or(Fault::Endless)
}

/// How citations and the list of sources are written.
#[derive(Clone, Debug)]
pub struct Style {
    pub(crate) root: El,
    pub(crate) macros: HashMap<String, El>,
    pub(crate) citation: El,
    pub(crate) bibliography: Option<El>,
}

/// How the text of a style names a source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Way {
    #[default]
    AuthorDate,
    Author,
    Number,
    /// A short name for each source, such as `Knu84`.
    Label,
    Note,
}

impl Way {
    const NAMES: [(&'static str, Way); 5] = [
        ("author-date", Way::AuthorDate),
        ("author", Way::Author),
        ("numeric", Way::Number),
        ("label", Way::Label),
        ("note", Way::Note),
    ];

    pub fn of(name: &str) -> Option<Way> {
        Way::NAMES.iter().find(|(n, _)| *n == name).map(|(_, w)| *w)
    }

    pub fn name(self) -> &'static str {
        Way::NAMES.iter().find(|(_, w)| *w == self).map_or("", |(n, _)| n)
    }
}

/// What a style says about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    pub id: String,
    pub title: String,
    pub short: Option<String>,
    /// The style that this one is the same as, under another name.
    pub parent: Option<String>,
    pub way: Way,
    /// Whether it says how to write a list of the sources.
    pub has_list: bool,
    /// The language that the style is always in.
    pub language: Option<String>,
    /// Who made it.
    pub makers: Vec<String>,
}

impl Style {
    /// Reads a style. One that only names another is not enough by itself.
    pub fn read(xml: &str) -> Result<Style, Fault> {
        let root = tree(xml)?;
        if root.name != "style" {
            return Err(Fault::NotStyle);
        }
        let Some(citation) = root.kid("citation").cloned() else {
            return Err(match about(&root).parent {
                Some(p) => Fault::NeedsParent(p),
                None => Fault::NotStyle,
            });
        };
        let bibliography = root.kid("bibliography").cloned();
        let named = |m: &El| Some((m.get("name")?.to_string(), m.clone()));
        let macros = root.all("macro").filter_map(named).collect();
        let mut known = HashMap::new();
        if !bibliography.iter().chain([&citation]).all(|e| e.extent(&macros, &mut known, 0).is_some()) {
            return Err(Fault::Endless);
        }
        Ok(Style { root, macros, citation, bibliography })
    }

    pub fn about(&self) -> About {
        about(&self.root)
    }

    /// What a style says about itself, also for one that only names another.
    pub fn about_xml(xml: &str) -> Result<About, Fault> {
        let root = tree(xml)?;
        if root.name == "style" { Ok(about(&root)) } else { Err(Fault::NotStyle) }
    }

    /// Has the style be in this language always.
    pub(crate) fn speak(&mut self, language: &str) {
        self.root.attrs.retain(|(n, _)| n != "default-locale");
        self.root.attrs.push(("default-locale".into(), language.into()));
    }

    pub(crate) fn is_note(&self) -> bool {
        self.root.get("class") == Some("note")
    }

    /// Whether an element, or a macro that it uses, writes this variable as text.
    pub(crate) fn writes(&self, el: &El, variable: &str) -> bool {
        let here = el.name == "text" && el.get("variable") == Some(variable);
        let used = el.get("macro").and_then(|m| self.macros.get(m)).is_some_and(|m| self.writes(m, variable));
        here || used || el.kids.iter().any(|k| self.writes(k, variable))
    }
}

fn about(root: &El) -> About {
    let info = root.kid("info").cloned().unwrap_or_default();
    let text = |name: &str| info.kid(name).map(|t| t.text.trim().to_string()).filter(|t| !t.is_empty());
    let maker = |m: &El| m.kid("name").map(|n| n.text.trim().to_string());
    let way = info.all("category").find_map(|c| Way::of(c.get("citation-format")?));
    let way = if root.get("class") == Some("note") { Way::Note } else { way.unwrap_or_default() };
    let parent = info.all("link").find(|l| l.get("rel") == Some("independent-parent"));
    About {
        id: text("id").unwrap_or_default(),
        title: text("title").unwrap_or_default(),
        short: text("title-short"),
        parent: parent.and_then(|l| l.get("href")).map(String::from),
        way,
        has_list: root.kid("bibliography").is_some(),
        language: root.get("default-locale").map(String::from),
        makers: info
            .kids
            .iter()
            .filter(|k| matches!(k.name.as_str(), "author" | "contributor"))
            .filter_map(maker)
            .collect(),
    }
}

// --- The words of a language -----------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Term {
    pub one: String,
    pub many: String,
    /// What a noun is, for the ordinals that go with it.
    pub gender: Option<String>,
    /// Which numbers an ordinal is for.
    pub matches: Option<String>,
}

/// The words, dates and habits of a language.
#[derive(Clone, Debug, Default)]
pub struct Locale {
    /// Such as `en-US`.
    pub(crate) language: String,
    /// By name, form and, for ordinals, gender.
    terms: HashMap<(String, String, String), Term>,
    pub(crate) dates: HashMap<String, El>,
    /// Commas and periods go within the quotation marks.
    pub(crate) inside: bool,
    /// Only the first day of a month is an ordinal.
    pub(crate) first_day_only: bool,
}

/// The dialect that a language is written in when none is said.
pub fn dialect(language: &str) -> &str {
    const USUAL: [(&str, &str); 40] = [
        ("af", "af-ZA"),
        ("ar", "ar"),
        ("bg", "bg-BG"),
        ("ca", "ca-AD"),
        ("cs", "cs-CZ"),
        ("cy", "cy-GB"),
        ("da", "da-DK"),
        ("de", "de-DE"),
        ("el", "el-GR"),
        ("en", "en-US"),
        ("es", "es-ES"),
        ("et", "et-EE"),
        ("eu", "eu"),
        ("fa", "fa-IR"),
        ("fi", "fi-FI"),
        ("fr", "fr-FR"),
        ("gl", "gl-ES"),
        ("he", "he-IL"),
        ("hr", "hr-HR"),
        ("hu", "hu-HU"),
        ("id", "id-ID"),
        ("is", "is-IS"),
        ("it", "it-IT"),
        ("ja", "ja-JP"),
        ("km", "km-KH"),
        ("ko", "ko-KR"),
        ("la", "la"),
        ("lt", "lt-LT"),
        ("lv", "lv-LV"),
        ("nb", "nb-NO"),
        ("nl", "nl-NL"),
        ("nn", "nn-NO"),
        ("pl", "pl-PL"),
        ("pt", "pt-PT"),
        ("ro", "ro-RO"),
        ("ru", "ru-RU"),
        ("sv", "sv-SE"),
        ("tr", "tr-TR"),
        ("vi", "vi-VN"),
        ("zh", "zh-CN"),
    ];
    let base = language.split('-').next().unwrap_or(language);
    USUAL.iter().find(|(l, _)| *l == base).map_or(language, |(_, d)| d)
}

impl Locale {
    /// The words for a style in a language. `file` gives the file of words of a language, when there is one.
    pub fn of(style: &Style, language: &str, file: &dyn Fn(&str) -> Option<String>) -> Locale {
        let base = dialect(language).to_string();
        let mut out = Locale { language: language.to_string(), ..Locale::default() };
        let mut done: Vec<&str> = Vec::new();
        for l in ["en-US", &base, language] {
            if done.contains(&l) {
                continue;
            }
            if let Some(Ok(root)) = file(l).map(|x| tree(&x)) {
                out.add(&root);
            }
            done.push(l);
        }
        let short = language.split('-').next().unwrap_or(language);
        let own = Some(language).filter(|l| *l != short).map(Some);
        for want in [None, Some(short)].into_iter().chain(own) {
            for l in style.root.all("locale").filter(|l| l.get("lang") == want) {
                out.add(l);
            }
        }
        out
    }

    fn add(&mut self, root: &El) {
        for o in root.all("style-options") {
            if let Some(v) = o.get("punctuation-in-quote") {
                self.inside = v == "true";
            }
            if let Some(v) = o.get("limit-day-ordinals-to-day-1") {
                self.first_day_only = v == "true";
            }
        }
        for d in root.all("date") {
            self.dates.insert(d.get("form").unwrap_or("text").to_string(), d.clone());
        }
        let ordinal = |t: &El| t.get("name").is_some_and(|n| n.starts_with("ordinal"));
        for terms in root.all("terms") {
            if terms.kids.iter().any(ordinal) {
                self.terms.retain(|(name, ..), _| !name.starts_with("ordinal"));
            }
            for t in terms.all("term") {
                let Some(name) = t.get("name") else { continue };
                let one = t.kid("single").map_or(&t.text, |s| &s.text).clone();
                let many = t.kid("multiple").map_or(&one, |s| &s.text).clone();
                let own = |n: &str| t.get(n).map(String::from);
                let key = (
                    name.to_string(),
                    t.get("form").unwrap_or("long").to_string(),
                    t.get("gender-form").unwrap_or("").to_string(),
                );
                self.terms.insert(key, Term { one, many, gender: own("gender"), matches: own("match") });
            }
        }
    }

    fn exact(&self, name: &str, form: &str, gender: &str) -> Option<&Term> {
        self.terms.get(&(name.to_string(), form.to_string(), gender.to_string()))
    }

    /// A word in a form, or in the form that comes closest.
    pub(crate) fn term(&self, name: &str, form: &str) -> Option<&Term> {
        let forms: &[&str] = match form {
            "verb-short" => &["verb-short", "verb", "long"],
            "symbol" => &["symbol", "short", "long"],
            "verb" => &["verb", "long"],
            "short" => &["short", "long"],
            _ => &["long"],
        };
        forms.iter().find_map(|f| self.exact(name, f, ""))
    }

    pub fn word(&self, name: &str, form: &str, many: bool) -> Option<&str> {
        self.term(name, form).map(|t| if many { t.many.as_str() } else { t.one.as_str() })
    }

    /// What comes after a number to make an ordinal of it.
    pub fn ordinal(&self, n: u64, gender: &str) -> &str {
        let find = |name: &str| self.exact(name, "long", gender).or_else(|| self.exact(name, "long", ""));
        let (two, one) = (n % 100, n % 10);
        let fits = |name: String, usual: &str, own: u64, at: u64| {
            // The word for this gender counts only when it is for this number too.
            [gender, ""].iter().find_map(|g| self.exact(&name, "long", g)).filter(|t| {
                match t.matches.as_deref().unwrap_or(usual) {
                    "whole-number" => n == own,
                    "last-two-digits" => two == own,
                    _ => at == own,
                }
            })
        };
        if find("ordinal").is_none() {
            // As it was in the first version of the language of styles.
            let name = match (one, two) {
                (1, t) if t != 11 => "ordinal-01",
                (2, t) if t != 12 => "ordinal-02",
                (3, t) if t != 13 => "ordinal-03",
                _ => "ordinal-04",
            };
            return find(name).map_or("", |t| &t.one);
        }
        if two >= 10
            && let Some(t) = fits(format!("ordinal-{two:02}"), "last-two-digits", two, two)
        {
            return &t.one;
        }
        if let Some(t) = fits(format!("ordinal-{one:02}"), "last-digit", one, one) {
            return &t.one;
        }
        find("ordinal").map_or("", |t| &t.one)
    }

    pub fn long_ordinal(&self, n: u64, gender: &str) -> Option<&str> {
        let name = format!("long-ordinal-{n:02}");
        let t = self.exact(&name, "long", gender).or_else(|| self.exact(&name, "long", ""))?;
        (1..=10).contains(&n).then_some(&t.one)
    }

    pub fn gender(&self, name: &str) -> &str {
        self.exact(name, "long", "").and_then(|t| t.gender.as_deref()).unwrap_or("")
    }

    /// Whether the language is English.
    pub fn is_english(&self) -> bool {
        self.language.starts_with("en")
    }
}
