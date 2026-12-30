//! The text of the Qur'an, and how a verse is found in it.
use sha2::{Digest, Sha256};
use write_quran::{Passage, bismillah, find, surah, surahs, verse};

fn at(surah: u16, from: u16, to: u16) -> Passage {
    Passage::new(surah, from, to).expect("no such verses")
}

/// The first that is found, as it is written in a text.
fn first(asked: &str) -> String {
    find(asked).first().map(Passage::reference).unwrap_or_default()
}

/// The sums are of the text as the Tanzil Project gives it, which was taken from two places.
#[test]
fn the_text_is_as_it_came() {
    let sum = |text: &str| Sha256::digest(text).iter().map(|b| format!("{b:02x}")).collect::<String>();
    assert_eq!(sum(write_quran::uthmani()), "fe8fd2e0ae4fd4c2d53975e7fce4da96480c7347d872adeaf71d2aac37d5e5a2");
    assert_eq!(write_quran::uthmani().lines().count(), 6236);
}

#[test]
fn every_surah_has_its_verses() {
    assert_eq!(surahs().len(), 114);
    assert_eq!(surahs().iter().map(|s| u32::from(s.verses)).sum::<u32>(), 6236);
    for s in surahs() {
        assert!((1..=s.verses).all(|n| verse(s.number, n).is_some_and(|v| !v.is_empty())), "{}", s.name);
        assert_eq!(verse(s.number, 0), None);
        assert_eq!(verse(s.number, s.verses + 1), None);
    }
    assert_eq!((verse(0, 1), verse(115, 1)), (None, None));
    let s = surah(2).unwrap();
    assert_eq!((s.name, s.arabic, s.verses), ("Al-Baqarah", "البقرة", 286));
    assert_eq!(verse(1, 5), Some("إِيَّاكَ نَعْبُدُ وَإِيَّاكَ نَسْتَعِينُ"));
    assert_eq!(verse(112, 4), Some("وَلَمْ يَكُن لَّهُۥ كُفُوًا أَحَدٌۢ"));
    assert_eq!(verse(114, 6), Some("مِنَ ٱلْجِنَّةِ وَٱلنَّاسِ"));
}

/// The text has it at the start of the first verse. Only in the first surah is it a verse.
#[test]
fn the_bismillah_stands_above_the_first_verse() {
    let line = "بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ";
    assert_eq!(verse(1, 1), Some(line));
    assert_eq!(verse(2, 1), Some("الٓمٓ"));
    assert_eq!(verse(112, 1), Some("قُلْ هُوَ ٱللَّهُ أَحَدٌ"));
    // These two have it with a doubled letter.
    assert_eq!(verse(95, 1), Some("وَٱلتِّينِ وَٱلزَّيْتُونِ"));
    assert_eq!(verse(97, 1), Some("إِنَّآ أَنزَلْنَٰهُ فِى لَيْلَةِ ٱلْقَدْرِ"));
    assert!(verse(9, 1).unwrap().starts_with("بَرَآءَةٌ"));
    let with: Vec<u16> = surahs().iter().map(|s| s.number).filter(|&n| bismillah(n).is_some()).collect();
    assert_eq!(with.len(), 112);
    assert!(!with.contains(&1) && !with.contains(&9));
    assert_eq!(bismillah(97), Some(line));
    // In the middle of a verse, where it belongs to the text.
    assert!(verse(27, 30).unwrap().ends_with(line));
}

#[test]
fn verses_are_named_as_in_a_text() {
    assert_eq!(at(2, 255, 255).reference(), "QS. Al-Baqarah [2]: 255");
    assert_eq!(at(2, 255, 257).reference(), "QS. Al-Baqarah [2]: 255–257");
    assert_eq!(at(2, 255, 255).reference_in_arabic(), "البقرة: ٢٥٥");
    assert_eq!(at(2, 255, 257).reference_in_arabic(), "البقرة: ٢٥٥–٢٥٧");
    assert_eq!(write_quran::digits(1068), "١٠٦٨");
    assert_eq!(Passage::new(2, 255, 287), None);
    assert_eq!(Passage::new(2, 5, 4), None);
    assert_eq!(Passage::new(2, 0, 4), None);
    let verses: Vec<_> = at(112, 1, 2).verses().collect();
    assert_eq!(verses, [(1, "قُلْ هُوَ ٱللَّهُ أَحَدٌ"), (2, "ٱللَّهُ ٱلصَّمَدُ")]);
}

#[test]
fn a_verse_is_found_by_its_number() {
    for asked in [
        "2:255",
        "2: 255",
        "2.255",
        "2/255",
        "2 255",
        "QS 2:255",
        "QS. 2 : 255",
        "Q.S. Al-Baqarah [2]: 255",
        "(QS. Al-Baqarah [2]: 255)",
        "QS Al-Baqarah/2: 255",
        "al baqarah 255",
        "Al-Baqarah: 255",
        "surat al-baqarah ayat 255",
        "baqarah 255",
        "albaqarah 255",
        "Al-Baqara 255",
        "٢:٢٥٥",
        "البقرة ٢٥٥",
        "سورة البقرة آية 255",
        "[البقرة: 255]",
    ] {
        assert_eq!(find(asked), [at(2, 255, 255)], "{asked}");
    }
    assert_eq!(find("2:255-257"), [at(2, 255, 257)]);
    assert_eq!(find("Al-Baqarah [2]: 255–257"), [at(2, 255, 257)]);
    assert_eq!(find("al-baqarah 2-5"), [at(2, 2, 5)]);
    assert_eq!(find("al-baqarah 2:5"), [at(2, 5, 5)]);
    // With a comma they are verses by themselves, and not all of those between.
    assert_eq!(find("2:255,257"), [at(2, 255, 255), at(2, 257, 257)]);
    assert_eq!(find("al-baqarah 1, 3, 5"), [at(2, 1, 1), at(2, 3, 3), at(2, 5, 5)]);
    assert_eq!(find("البقرة ٢٥٥، ٢٥٧"), [at(2, 255, 255), at(2, 257, 257)]);
    // The last number that is there, and no more.
    for asked in ["2:287", "115:1", "2:0", "0:1", "2:5-3", "2:99999999999", "", " ", ":", "()", "an-nas 7"] {
        assert_eq!(find(asked), [], "{asked}");
    }
}

/// Names have many spellings, and some surahs have two names.
#[test]
fn a_surah_is_found_by_its_name() {
    for (number, asked) in [
        (1, "fatihah, al fatiha, Al-Faatiha"),
        (3, "ali imran, al imran, Ali 'Imran, Aal-i-Imraan, alimron"),
        (4, "nisa, annisa, An-Nisaa'"),
        (5, "maidah, al maaida"),
        (9, "taubah, tawbah, at-tawba, baraah"),
        (17, "isra, al-israa, bani israil"),
        (18, "kahf, al kahfi"),
        (20, "taha, ta ha, thaha, Taa-Haa"),
        (26, "syuara, ash-shu'araa, asy syu'ara"),
        (32, "sajdah, as sajda"),
        (36, "yasin, ya sin, yaseen, yaasiin"),
        (38, "sad, shad, saad"),
        (39, "zumar"),
        (40, "ghafir, gafir, al mu'min"),
        (41, "fussilat, fushshilat"),
        (45, "jasiyah, jatsiyah, jathiya"),
        (51, "zariyat, adz-dzariyat, adh-dhaariyat"),
        (55, "rahman, ar rohman, ar-rahmaan"),
        (56, "waqiah, al-waqi'ah, waaqia"),
        (58, "mujadalah, al-mujadilah, al-mujaadila"),
        (59, "hasyr, al hashr"),
        (62, "jumuah, jumu'a"),
        (64, "tagabun, taghabun"),
        (74, "muddassir, muddatstsir, muddaththir"),
        (76, "insan, ad-dahr"),
        (87, "a'la, al-a'laa"),
        (93, "duha, dhuha, ad-dhuhaa"),
        (94, "syarh, insyirah, al insyiroh"),
        (96, "alaq, al-'alaq, iqra"),
        (106, "quraisy, quraysh, quraish"),
        (108, "kausar, kautsar, kawthar"),
        (111, "lahab, masad"),
        (112, "ikhlas, al ikhlash"),
        (114, "nas, an naas"),
        // As many write them in Indonesia.
        (23, "al-mukminun, mukminun"),
        (31, "lukman"),
        (35, "fathir"),
        (37, "ash shaffat, as-saffat"),
        (40, "al mukmin"),
        (60, "al mumtahanah, mumtahinah"),
        (65, "ath-thalaq, at talak"),
        (75, "al qiyamah, kiyamah"),
        (82, "al infithar"),
        (83, "al muthaffifin, al mutafifin"),
        (89, "al fajar, fajar"),
        (97, "al qadar, al-kadar"),
        (98, "al bayinah, al bayyinah"),
        (103, "al ashar, al 'ashr"),
        (109, "al kaafiruun"),
    ] {
        for asked in asked.split(", ") {
            assert_eq!(first(asked), at(number, 1, 1).reference(), "{asked}");
        }
    }
    // Every name finds its own surah first.
    for s in surahs() {
        assert_eq!(first(s.name), at(s.number, 1, 1).reference());
        assert_eq!(first(&format!("{} {}", s.arabic, s.verses)), at(s.number, s.verses, s.verses).reference());
    }
    // What a name begins with is enough.
    assert_eq!(first("baq 3"), at(2, 3, 3).reference());
}

#[test]
fn a_verse_is_found_by_its_words() {
    // As it is typed, with marks, and as it stands in a mushaf.
    for asked in
        ["اياك نعبد", "إياك نعبد وإياك نستعين", "إِيَّاكَ نَعْبُدُ", "ٱللَّهُ لَآ إِلَٰهَ إِلَّا هُوَ ٱلْحَىُّ", "الله لا إله إلا هو الحي القيوم"]
    {
        let found = find(asked);
        assert!(!found.is_empty() && found.len() < 4, "{asked}: {}", found.len());
    }
    assert_eq!(find("اياك نعبد"), [at(1, 5, 5)]);
    // Spelled as today, as in a mushaf, and with the letters of a Persian or an Urdu keyboard.
    for asked in ["أقيموا الصلاة", "وَأَقِيمُوا۟ ٱلصَّلَوٰةَ", "اقیموا الصلاة"]
    {
        assert!(find(asked).contains(&at(2, 43, 43)), "{asked}");
    }
    assert!(find("يا أيها الذين آمنوا").len() > 80);
    // A verse with the word itself comes before those that have it in a longer one.
    let found = find("كوثر");
    assert_eq!(found, [at(108, 1, 1)]);
    let found = find("قل هو الله أحد");
    assert_eq!(found, [at(112, 1, 1)]);
    // Also where the word is the first or the last of its verse.
    let found = find("احد");
    let place = found.iter().position(|p| *p == at(112, 1, 1)).unwrap();
    let whole = |p: &Passage| verse(p.surah, p.from).unwrap().split(' ').any(|w| w.starts_with("أَحَد"));
    assert!(found[..=place].iter().all(whole), "{place} of {}", found.len());
    // Words that do not stand side by side.
    assert_eq!(find("الصمد احد"), []);
    assert_eq!(find("السموات سنة نوم"), [at(2, 255, 255)]);
    // Its own words, but not those of the line above it.
    assert!(find("بسم الله الرحمن الرحيم").iter().all(|p| [1, 27].contains(&p.surah)));
    assert_eq!(find("ء ب"), []);
    assert_eq!(find("hello world"), []);
}

/// What a verse is copied from can have brackets, and the number after it.
#[test]
fn a_verse_is_found_by_a_copy_of_it() {
    for s in surahs() {
        for n in (1..=s.verses).skip(usize::from(s.number % 3)).step_by(3) {
            let text = verse(s.number, n).unwrap();
            if text.chars().count() > 40 {
                assert!(find(text).contains(&at(s.number, n, n)), "{}:{n}", s.number);
            }
        }
    }
    assert_eq!(find("﴿ٱللَّهُ ٱلصَّمَدُ ۝٢﴾"), [at(112, 2, 2)]);
    // The text can begin with the name of a surah.
    for (surah, n) in [(48, 29), (2, 197), (101, 1), (20, 1)] {
        let text = format!("\u{FD3F}{}\u{A0}\u{6DD}{}\u{FD3E}", verse(surah, n).unwrap(), write_quran::digits(n));
        assert_eq!(find(&text).first(), Some(&at(surah, n, n)), "{text}");
    }
    // Of verses with the same text, the number tells which one is meant.
    let same = verse(55, 13).unwrap();
    assert_eq!(find(same).len(), 31);
    assert_eq!(find(&format!("{same} ۝٢١"))[0], at(55, 21, 21));
}

/// As the guideline for Arabic in Indonesian has it: a turned comma for ʿain, an apostrophe for hamza.
#[test]
fn the_signs_in_names_are_those_for_their_letters() {
    for s in surahs() {
        assert!(!s.name.contains('\''), "{}", s.name);
        let ains = s.arabic.chars().filter(|c| *c == 'ع').count();
        assert_eq!(s.name.chars().filter(|c| *c == '‘').count(), ains, "{}", s.name);
        if s.name.contains('’') {
            assert!(s.arabic.contains(['ء', 'أ', 'إ', 'ئ', 'ؤ']), "{}", s.name);
        }
    }
}

/// A name in a reference stands in the text of someone, so it has to be spelled right there.
#[test]
fn the_names_in_arabic_have_a_hamza_only_where_it_is_sounded() {
    let arabic = |n: u16| surah(n).unwrap().arabic;
    assert_eq!([14, 76, 82, 84].map(arabic), ["إبراهيم", "الإنسان", "الانفطار", "الانشقاق"]);
}

/// With letters such as those of the panel for transliteration.
#[test]
fn a_surah_is_found_by_its_name_in_letters_of_scholars() {
    for (number, asked) in [
        (15, "al-ḥijr"),
        (18, "al-kahf, Sūrat al-Kahf"),
        (45, "al-Jāṯiya, al-Jāṡiyah"),
        (51, "aḏ-Ḏāriyāt, aż-Żāriyāt"),
        (74, "al-Muddaṯṯir"),
        (89, "al-Faǧr"),
        (108, "al-Kauṯar"),
        (112, "al-Iḫlāṣ"),
    ] {
        for asked in asked.split(", ") {
            assert_eq!(first(asked), at(number, 1, 1).reference(), "{asked}");
        }
    }
}
