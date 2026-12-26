//! Scripts that are written from right to left, and the fonts for them.
use crate::fonts::is_serif;

/// A script that is written from right to left and has letters of its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RtlScript {
    Hebrew,
    Arabic,
    Syriac,
    Thaana,
}

impl RtlScript {
    /// The script of a letter, or of a mark or sign that is used only with it.
    pub fn of(c: char) -> Option<RtlScript> {
        match c as u32 {
            0x590..=0x5FF | 0xFB1D..=0xFB4F => Some(RtlScript::Hebrew),
            0x600..=0x6FF | 0x750..=0x77F | 0x870..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFC => {
                Some(RtlScript::Arabic)
            }
            0x700..=0x74F | 0x860..=0x86F => Some(RtlScript::Syriac),
            0x780..=0x7BF => Some(RtlScript::Thaana),
            _ => None,
        }
    }
}

/// The fonts of Write for right-to-left text that anyone can get under the same name, so they can be chosen (RL-06).
pub const OFFERED: &[&str] = &[
    "Amiri",
    "Amiri Quran",
    "David Libre",
    "DigitalKhatt New Madina",
    "Frank Ruhl Libre",
    "Noto Naskh Arabic",
    "Noto Nastaliq Urdu",
    "Noto Sans Arabic",
    "Noto Sans Syriac",
    "Noto Sans Thaana",
    "Scheherazade New",
];

/// Whether a font that comes with Write is there for these scripts.
pub fn is_for_them(font: &str) -> bool {
    font.ends_with(" Rtl CF") || OFFERED.contains(&font)
}

/// What stands in for a font of Word or one that is much used in it, by a part of the name.
type StandIns = &'static [(&'static [&'static str], &'static str)];

/// These have both Arabic and Hebrew. The first four take the same space (RL-03), the others look alike.
const BOTH: StandIns = &[
    (&["times"], "Tinos Rtl CF"),
    (&["calibri"], "Celeborn Rtl CF"),
    (&["courier", "consolas"], "Curunir Rtl CF"),
    (&["arial", "helvetica"], "Arimo Rtl CF"),
    (&["tahoma"], "Tulkas CF"),
    (&["segoe"], "Sindar CF"),
];

const ARABIC: StandIns = &[
    (&["nasta", "urdu typesetting"], "Noto Nastaliq Urdu"),
    (&["uthman", "kfgqpc", "mushaf"], "DigitalKhatt New Madina"),
    (&["quran"], "Amiri Quran"),
    (&["traditional arabic", "scheherazade", "lateef", "misbah"], "Scheherazade New"),
    (&["arabic typesetting", "aldhabi", "amiri"], "Amiri"),
    (&["simplified arabic", "majalla", "naskh", "nazanin", "lotus", "mitra", "zar", "compset"], "Noto Naskh Arabic"),
    (&["andalus", "titr", "koodak", "homa", "yekan", "iransans", "vazir", "dubai", "noto sans"], "Noto Sans Arabic"),
];

const HEBREW: StandIns = &[(&["david"], "David Libre"), (&["frank", "narkisim"], "Frank Ruhl Libre")];

/// The font of Write that stands in for this one, given in small letters, in words of a script.
pub fn stand_in(name: &str, script: RtlScript) -> Option<&'static str> {
    let own = match script {
        RtlScript::Arabic => ARABIC,
        RtlScript::Hebrew => HEBREW,
        RtlScript::Syriac | RtlScript::Thaana => return None,
    };
    BOTH.iter().chain(own).find(|(parts, _)| parts.iter().any(|p| name.contains(p))).map(|(_, f)| *f)
}

/// The fonts of Write to try for words of a script after those, best first.
pub fn usual(name: &str, script: RtlScript) -> Vec<&'static str> {
    const SERIF: [&str; 2] = ["cambria", "georgia"];
    let serif = !name.contains("sans") && (is_serif(name) || SERIF.iter().any(|s| name.contains(s)));
    let more: &[&str] = match script {
        RtlScript::Arabic => &["Noto Naskh Arabic", "Scheherazade New", "Amiri"],
        RtlScript::Hebrew => &["David Libre"],
        RtlScript::Syriac => &["Noto Sans Syriac"],
        RtlScript::Thaana => &["Noto Sans Thaana"],
    };
    [&[if serif { "Tinos Rtl CF" } else { "Arimo Rtl CF" }], more].concat()
}
