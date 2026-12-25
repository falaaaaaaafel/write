//! How a number reads in the formats that lists, pages and notes can have. They are as Word was seen to
//! write them, for each number up to 60 and some of those after it.

const DIGITS: &str = "〇一二三四五六七八九";
const ROUND: &str = "○一二三四五六七八九";
const ZERO: &str = "零一二三四五六七八九";
const KOREAN: &str = "영일이삼사오육칠팔구";

/// Counting in tens, hundreds and so on, as in Chinese.
struct Counting {
    digits: &'static str,
    /// Ten, a hundred, a thousand and ten thousand.
    units: &'static str,
    /// Whether one ten is just ten: never, only when nothing comes before it, or always. The same holds
    /// for a hundred and a thousand when it is always so.
    bare: Bare,
    /// What stands in for places that are skipped.
    gap: Option<char>,
}

#[derive(Clone, Copy, PartialEq)]
enum Bare {
    Never,
    Teens,
    Always,
}

fn nth(set: &str, i: usize) -> char {
    set.chars().nth(i).unwrap_or(' ')
}

/// Each digit on its own.
fn digits(n: u32, set: &str) -> String {
    n.to_string().bytes().map(|b| nth(set, usize::from(b - b'0'))).collect()
}

impl Counting {
    fn write(&self, n: u32) -> String {
        if n == 0 {
            return nth(self.digits, 0).to_string();
        }
        let mut out = String::new();
        if n >= 10_000 {
            let high = n / 10_000;
            // One ten thousand keeps its one, except in Korean.
            if high > 1 || self.digits != KOREAN {
                out = self.thousands(high, false);
            }
            out.push(nth(self.units, 3));
        }
        let low = n % 10_000;
        if n > 10_000 && low > 0 && low < 1000 {
            out.extend(self.gap);
        }
        out + &self.thousands(low, n < 20)
    }

    fn thousands(&self, n: u32, teens: bool) -> String {
        let (mut out, mut skipped) = (String::new(), false);
        for (place, by) in [(2, 1000), (1, 100), (0, 10)] {
            let d = n / by % 10;
            if d == 0 {
                skipped |= !out.is_empty();
                continue;
            }
            if std::mem::take(&mut skipped) {
                out.extend(self.gap);
            }
            let bare = self.bare == Bare::Always || self.bare == Bare::Teens && teens;
            if d > 1 || !bare {
                out.push(nth(self.digits, d as usize));
            }
            out.push(nth(self.units, place));
        }
        if !n.is_multiple_of(10) {
            if skipped {
                out.extend(self.gap);
            }
            out.push(nth(self.digits, (n % 10) as usize));
        }
        out
    }
}

/// The letters of a set, and after the last one the same twice, up to so many times.
fn repeated(n: u32, set: &[&str], most: u32) -> String {
    let Some(i) = n.checked_sub(1) else { return String::new() };
    let i = (i % most) as usize;
    set[i % set.len()].repeat(i / set.len() + 1)
}

/// The same for sets of which every sign is one character.
fn letters(n: u32, set: &str, times: u32) -> String {
    let Some(i) = n.checked_sub(1) else { return String::new() };
    let count = set.chars().count() as u32;
    let i = i % (count * times);
    nth(set, (i % count) as usize).to_string().repeat((i / count + 1) as usize)
}

/// A sign for each number, and digits for those that have none.
fn signs(n: u32, set: &str) -> String {
    let sign = n.checked_sub(1).and_then(|i| set.chars().nth(i as usize));
    sign.map_or_else(|| n.to_string(), String::from)
}

/// Signs that begin anew after the last one.
fn around(n: u32, set: &str) -> String {
    let count = set.chars().count() as u32;
    n.checked_sub(1).map_or_else(|| n.to_string(), |i| nth(set, (i % count) as usize).to_string())
}

fn english(n: u32, ordinal: bool) -> String {
    const ONES: [&str; 20] = [
        "",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    let mut words: Vec<String> = Vec::new();
    let under = |n: u32, words: &mut Vec<String>| {
        if n >= 100 {
            words.extend([ONES[(n / 100) as usize].to_string(), "hundred".into()]);
        }
        let n = n % 100;
        match (n / 10, n % 10) {
            (0 | 1, _) if n > 0 => words.push(ONES[n as usize].into()),
            (_, 0) if n > 0 => words.push(TENS[(n / 10) as usize].into()),
            (t, o) if n > 0 => words.push(format!("{}-{}", TENS[t as usize], ONES[o as usize])),
            _ => {}
        }
    };
    for (by, name) in [(1_000_000_000, "billion"), (1_000_000, "million"), (1000, "thousand")] {
        if n / by > 0 {
            under(n / by % 1000, &mut words);
            words.push(name.into());
        }
    }
    under(n % 1000, &mut words);
    if n == 0 {
        words.push("zero".into());
    }
    let mut out = words.join(" ");
    if ordinal {
        let from = out.rfind([' ', '-']).map_or(0, |i| i + 1);
        let last = match &out[from..] {
            "one" => "first".to_string(),
            "two" => "second".into(),
            "three" => "third".into(),
            "five" => "fifth".into(),
            "eight" => "eighth".into(),
            "nine" => "ninth".into(),
            "twelve" => "twelfth".into(),
            w if w.ends_with('y') => format!("{}ieth", &w[..w.len() - 1]),
            w => format!("{w}th"),
        };
        out.replace_range(from.., &last);
    }
    out
}

fn korean(n: u32) -> String {
    const ONES: [&str; 10] = ["", "하나", "둘", "셋", "넷", "다섯", "여섯", "일곱", "여덟", "아홉"];
    const TENS: [&str; 10] = ["", "열", "스물", "서른", "마흔", "쉰", "예순", "일흔", "여든", "아흔"];
    match n {
        0 => "0".into(),
        1..=99 => format!("{}{}", TENS[(n / 10) as usize], ONES[(n % 10) as usize]),
        _ => number_of(n, "koreanCounting"),
    }
}

fn vietnamese(n: u32) -> String {
    const ONES: [&str; 10] = ["không", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín"];
    if n == 0 {
        return ONES[0].into();
    }
    // It never counts further than a thousand.
    let n = (n - 1) % 1000 + 1;
    if n == 1000 {
        return "một ngàn".into();
    }
    let (h, t, o) = (n / 100, n / 10 % 10, n % 10);
    let mut out: Vec<&str> = Vec::new();
    if h > 0 {
        out.extend([ONES[h as usize], "trăm"]);
    }
    match t {
        0 if h > 0 && o > 0 => out.push("lẻ"),
        0 => {}
        1 => out.push("mười"),
        _ => out.extend([ONES[t as usize], "mươi"]),
    }
    match o {
        0 => {}
        1 if t > 1 => out.push("mốt"),
        5 if t > 0 => out.push("lăm"),
        _ => out.push(ONES[o as usize]),
    }
    out.join(" ")
}

fn thai(n: u32) -> String {
    const ONES: [&str; 10] = ["ศูนย์", "หนึ่ง", "สอง", "สาม", "สี่", "ห้า", "หก", "เจ็ด", "แปด", "เก้า"];
    if n >= 1_000_000 {
        let rest = n % 1_000_000;
        return format!("{}ล้าน{}", thai(n / 1_000_000), if rest > 0 { thai(rest) } else { String::new() });
    }
    let mut out = String::new();
    for (by, unit) in [(100_000, "แสน"), (10_000, "หมื่น"), (1000, "พัน"), (100, "ร้อย"), (10, "สิบ")]
    {
        match (n / by % 10, by) {
            (0, _) => continue,
            (1, 10) => {}
            (2, 10) => out.push_str("ยี่"),
            (d, _) => out.push_str(ONES[d as usize]),
        }
        out.push_str(unit);
    }
    match n % 10 {
        0 if n > 0 => {}
        1 if n > 1 => out.push_str("เอ็ด"),
        d => out.push_str(ONES[d as usize]),
    }
    out
}

/// Letters that stand for numbers and are added up.
fn hebrew(n: u32) -> String {
    let Some(i) = n.checked_sub(1) else { return String::new() };
    let mut left = i % 392 + 1;
    let mut out = String::new();
    // The letters for 15 and 16 would spell a holy name.
    for (v, s) in [
        (300, "ש"),
        (200, "ר"),
        (100, "ק"),
        (90, "צ"),
        (80, "פ"),
        (70, "ע"),
        (60, "ס"),
        (50, "נ"),
        (40, "מ"),
        (30, "ל"),
        (20, "כ"),
        (16, "טז"),
        (15, "טו"),
        (10, "י"),
        (9, "ט"),
        (8, "ח"),
        (7, "ז"),
        (6, "ו"),
        (5, "ה"),
        (4, "ד"),
        (3, "ג"),
        (2, "ב"),
        (1, "א"),
    ] {
        if left >= v && !(matches!(v, 15 | 16) && left != v) {
            out.push_str(s);
            left -= v;
        }
    }
    out
}

/// The highest number that some formats know. They begin anew after it.
fn short(n: u32) -> u32 {
    n.checked_sub(1).map_or(0, |i| i % 32767 + 1)
}

fn roman(n: u32) -> String {
    let mut left = short(n);
    let mut out = String::new();
    for (v, s) in [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while left >= v {
            out.push_str(s);
            left -= v;
        }
    }
    out
}

/// Writes a number in one of the formats used for lists, pages and notes, by its name in files. One of the
/// reader's own is an example, such as `001, 002, 003, ...`.
pub fn number(n: i32, format: &str) -> String {
    match u32::try_from(n) {
        Ok(n) => number_of(n, format),
        Err(_) => n.to_string(),
    }
}

fn number_of(n: u32, format: &str) -> String {
    let count = |digits, units, bare, gap| Counting { digits, units, bare, gap }.write(n);
    match format {
        "none" => String::new(),
        "upperRoman" => roman(n),
        "lowerRoman" => roman(n).to_lowercase(),
        "upperLetter" => letters(n, "ABCDEFGHIJKLMNOPQRSTUVWXYZ", 30),
        "lowerLetter" => letters(n, "abcdefghijklmnopqrstuvwxyz", 30),
        "russianUpper" => letters(n, "АБВГДЕЖЗИКЛМНОПРСТУФХЦЧШЩЫЭЮЯ", 30),
        "russianLower" => letters(n, "абвгдежзиклмнопрстуфхцчшщыэюя", 30),
        "arabicAlpha" => letters(n, "أبتثجحخدذرزسشصضطظعغفقكلمنهوي", 14),
        "arabicAbjad" => letters(n, "أبجدهوزحطيكلمنسعفصقرشتثخذضظغ", 14),
        "thaiLetters" => letters(n, "กขคงจฉชซฌญฎฏฐฑฒณดตถทธนบปผฝพฟภมยรลวศษสหฬอฮ", 30),
        "chicago" => letters(n, "*†‡§", 30),
        "hindiVowels" => {
            let all: Vec<String> = "कखगघङचछजझञटठडढणतथदधनऩपफबभमयरऱलळऴवशषसह".chars().map(String::from).collect();
            repeated(n, &all.iter().map(String::as_str).collect::<Vec<_>>(), 304)
        }
        "hindiConsonants" => {
            let all = ["अ", "आ", "इ", "ई", "उ", "ऊ", "ऋ", "ऌ", "ऍ", "ऎ", "ए", "ऐ", "ऑ", "ऒ", "ओ", "औ", "अं", "अः"];
            repeated(n, &all, 304)
        }
        "hebrew1" => hebrew(n),
        "hebrew2" => n.checked_sub(1).map_or_else(String::new, |i| {
            let i = i % 392;
            "ת".repeat((i / 22) as usize) + &nth("אבגדהוזחטיכלמנסעפצקרשת", (i % 22) as usize).to_string()
        }),
        "decimalZero" => format!("{n:02}"),
        "ordinal" => {
            let end = match (n % 100, n % 10) {
                (11..=13, _) => "th",
                (_, 1) => "st",
                (_, 2) => "nd",
                (_, 3) => "rd",
                _ => "th",
            };
            format!("{n}{end}")
        }
        "cardinalText" | "ordinalText" => {
            let words = english(n, format == "ordinalText");
            words[..1].to_uppercase() + &words[1..]
        }
        "hex" => {
            if n <= 0xFFFF {
                format!("{n:X}")
            } else {
                String::new()
            }
        }
        "numberInDash" => format!("- {n} -"),
        "decimalEnclosedCircle" => signs(n, "①②③④⑤⑥⑦⑧⑨⑩⑪⑫⑬⑭⑮⑯⑰⑱⑲⑳"),
        "decimalEnclosedCircleChinese" => signs(n, "①②③④⑤⑥⑦⑧⑨⑩"),
        "decimalEnclosedFullstop" => signs(n, "⒈⒉⒊⒋⒌⒍⒎⒏⒐⒑⒒⒓⒔⒕⒖⒗⒘⒙⒚⒛"),
        "decimalEnclosedParen" => signs(n, "⑴⑵⑶⑷⑸⑹⑺⑻⑼⑽⑾⑿⒀⒁⒂⒃⒄⒅⒆⒇"),
        "ideographEnclosedCircle" => signs(n, "㈠㈡㈢㈣㈤㈥㈦㈧㈨㈩"),
        "ideographTraditional" => signs(n, "甲乙丙丁戊己庚辛壬癸"),
        "ideographZodiac" => signs(n, "子丑寅卯辰巳午未申酉戍亥"),
        "ideographZodiacTraditional" if n > 0 => {
            around(n, "甲乙丙丁戊己庚辛壬癸") + &around(n, "子丑寅卯辰巳午未申酉戍亥")
        }
        "aiueo" => around(n, "ｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾛﾜｦﾝ"),
        "iroha" => around(n, "ｲﾛﾊﾆﾎﾍﾄﾁﾘﾇﾙｦﾜｶﾖﾀﾚｿﾂﾈﾅﾗﾑｳヰﾉｵｸﾔﾏｹﾌｺｴﾃｱｻｷﾕﾒﾐｼヱﾋﾓｾｽﾝ"),
        "aiueoFullWidth" => {
            around(n, "アイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワヲン")
        }
        "irohaFullWidth" => around(
            n,
            "イロハニホヘトチリヌルヲワカヨタレソツネナラムウヰノオクヤマケフコエテアサキユメミシヱヒモセスン",
        ),
        "ganada" => around(n, "가나다라마바사아자차카타파하"),
        "chosung" => around(n, "ㄱㄴㄷㄹㅁㅂㅅㅇㅈㅊㅋㅌㅍㅎ"),
        "decimalFullWidth" | "decimalFullWidth2" => digits(n, "０１２３４５６７８９"),
        "hindiNumbers" => digits(short(n), "०१२३४५६७८९"),
        "thaiNumbers" => digits(short(n), "๐๑๒๓๔๕๖๗๘๙"),
        "ideographDigital" => digits(n, DIGITS),
        "japaneseDigitalTenThousand" => {
            if n < 10_000 {
                digits(n, DIGITS)
            } else {
                String::new()
            }
        }
        "taiwaneseDigital" => digits(n, ROUND),
        "taiwaneseCounting" | "chineseCounting" if n == 0 || n > 99 => digits(n, ROUND),
        "taiwaneseCounting" | "chineseCounting" => count(ROUND, "十百千萬", Bare::Teens, None),
        "koreanDigital" => digits(n, KOREAN),
        "koreanDigital2" => digits(n, ZERO),
        "japaneseCounting" => count(DIGITS, "十百千万", Bare::Always, None),
        "japaneseLegal" => count("〇壱弐参四伍六七八九", "拾百阡萬", Bare::Never, None),
        "chineseCountingThousand" => count(DIGITS, "十百千万", Bare::Teens, Some('〇')),
        "taiwaneseCountingThousand" => count(ZERO, "十百千萬", Bare::Teens, Some('零')),
        "ideographLegalTraditional" => count("零壹貳參肆伍陸柒捌玖", "拾佰仟萬", Bare::Never, Some('零')),
        "chineseLegalSimplified" => count("零壹贰叁肆伍陆柒捌玖", "拾佰仟萬", Bare::Never, Some('零')),
        "koreanCounting" => count(KOREAN, "십백천만", Bare::Always, None),
        "koreanLegal" => korean(n),
        "vietnameseCounting" => vietnamese(n),
        "thaiCounting" => thai(n),
        own if own.starts_with('0') => {
            let wide = own.bytes().take_while(u8::is_ascii_digit).count().min(20);
            format!("{n:0wide$}")
        }
        _ => n.to_string(),
    }
}
