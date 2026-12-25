//! What the dictionaries know, and what they suggest.
use write_spell::{Fit, Language, Mistake, Speaks, Speller, words};

fn wrong(language: Language, text: &str) -> Vec<String> {
    let s = Speller::default();
    s.check(language, &words(text), true).into_iter().map(|m| m.word.text).collect()
}

/// Each dictionary lacks some words that the other has. Those are right, unless the word is spelled otherwise there.
#[test]
fn both_kinds_of_english_know_the_same_words() {
    let new = "webpage storyline podcast cybersecurity rainforest cancelled theatre catalogue";
    assert_eq!(wrong(Language::American, new), [""; 0]);
    assert_eq!(wrong(Language::British, new), [""; 0]);
    let british = "centre metres behaviour aluminium programme mould neighbouring civilisation";
    let all: Vec<&str> = british.split(' ').filter(|w| *w != "programme").collect();
    assert_eq!(wrong(Language::American, british), all);
    assert_eq!(wrong(Language::British, british), [""; 0]);
    assert_eq!(wrong(Language::British, "center traveler favorite"), ["center", "traveler", "favorite"]);
}

#[test]
fn tags_lead_to_languages() {
    let of = |tag| Language::of(tag);
    assert_eq!([of("id-ID"), of("id"), of("in-ID")], [Some(Language::Indonesian); 3]);
    assert_eq!([of("en-US"), of("en"), of("en-PH")], [Some(Language::American); 3]);
    assert_eq!([of("en-GB"), of("en-AU"), of("en_IN")], [Some(Language::British); 3]);
    assert_eq!([of("de-DE"), of("x-none"), of("")], [None; 3]);
}

#[test]
fn english_words_are_known() {
    let text = "The quick brown foxes don't organize well-known colors, she said. It's London's e-mail";
    assert_eq!(wrong(Language::American, text), Vec::<String>::new());
    assert_eq!(
        wrong(Language::American, "teh recieve definately colour organise london"),
        ["teh", "recieve", "definately", "colour", "organise", "london"]
    );
    // In Britain both of these are right.
    assert_eq!(wrong(Language::British, "colour organise organize analyse color analyze"), ["color", "analyze"]);
}

#[test]
fn indonesian_words_are_known_with_all_that_is_put_around_them() {
    let text = "Penelitiannya menunjukkan bahwa keberlanjutan program itu diproduksi dan dioperasikan oleh \
        masyarakat setempat sehingga posisinya terjadinya menjadikannya ketidakpuasan kesalahpahaman \
        berkebangsaan disutradarai dipersenjatai ketidakmampuan mempertanggungjawabkan rumah-rumah berabad-abad \
        menyebut-nyebut memuji-muji dihubung-hubungkan seolah-olahnya terhirup ditorehkan tertular \
        film-filmnya bebatuan perfilman terpadat terbentuklah situlah kesepuluh pascasarjana antarnegara nonaktif \
        mengecat mengebom menyihir memilih menulis mengirim memproduksi menstabilkan memopulerkan mengonfirmasi \
        terencana bekerja belajar beragam pesepeda digital daring luring kami tempatkan se-Indonesia pra-Islam \
        Jakarta Qur'an keluar dibalik Karna Puteri Dr Prof Drs Ir hlm dll dsb dst dkk km kg cm Rp Jl";
    assert_eq!(wrong(Language::Indonesian, text), Vec::<String>::new());
}

#[test]
fn indonesian_mistakes_are_seen() {
    let text = "dimana diantara diantaranya dibawah didalamnya kedepan kedepannya disamping keatas dirumah \
        menunjukan menunjukannya kekuasan kebiasan mengunakan menganti pengunaan lainya memasukan menggerakan \
        berkerja merubah dirubah memilki perusahan apapun siapapun kerjasama terimakasih seringkali \
        analisa menganalisa resiko beresiko praktek aktifitas mempengaruhi mengkonsumsi jakarta tdak yg";
    let all: Vec<&str> = text.split_whitespace().collect();
    assert_eq!(wrong(Language::Indonesian, text), all);
}

#[test]
fn names_are_names_in_any_language() {
    assert_eq!(wrong(Language::Indonesian, "Microsoft Washington Shakespeare microsoft"), ["microsoft"]);
    assert_eq!(wrong(Language::American, "Jakarta Yogyakarta Surabaya surabaya"), ["surabaya"]);
    // Within a sentence a capital says that it is a name, whatever language that is in.
    let text = "Software itu dari World Health Organization. Building itu dari Groupp dan group.";
    assert_eq!(wrong(Language::Indonesian, text), ["Software", "Building", "Groupp", "group"]);
    assert_eq!(wrong(Language::American, "The Rumah Sakit Umum is a rumah. Rumah"), ["rumah", "Rumah"]);
}

#[test]
fn what_was_meant_comes_first() {
    let s = Speller::default();
    let first = |language, word: &str| s.suggest(language, word).first().cloned().unwrap_or_default();
    let indonesian = [
        ("tdak", "tidak"),
        ("yg", "yang"),
        ("dimana", "di mana"),
        ("Dibawah", "Di bawah"),
        ("didalamnya", "di dalamnya"),
        ("kedepan", "ke depan"),
        ("menunjukan", "menunjukkan"),
        ("kekuasan", "kekuasaan"),
        ("mengunakan", "menggunakan"),
        ("lainya", "lainnya"),
        ("apapun", "apa pun"),
        ("kerjasama", "kerja sama"),
        ("terimakasih", "terima kasih"),
        ("seringkali", "sering kali"),
        ("analisa", "analisis"),
        ("menganalisa", "menganalisis"),
        ("beresiko", "berisiko"),
        ("mengkonsumsi", "mengonsumsi"),
        ("mempublikasikan", "memublikasikan"),
        ("mensosialisasikan", "menyosialisasikan"),
        ("perushaan", "perusahaan"),
        ("Penelitain", "Penelitian"),
        ("jakarta", "Jakarta"),
        ("diproduski", "diproduksi"),
        ("berkerja", "bekerja"),
    ];
    let got: Vec<_> = indonesian.iter().map(|(w, _)| (*w, first(Language::Indonesian, w))).collect();
    assert_eq!(got, indonesian.map(|(w, r)| (w, r.to_string())));
    let english = [
        ("teh", "the"),
        ("recieve", "receive"),
        ("Definately", "Definitely"),
        ("alot", "a lot"),
        ("london", "London"),
        ("dont", "don't"),
        ("smal", "small"),
        ("goverment", "government"),
        ("seperate", "separate"),
        ("Untill", "Until"),
    ];
    let got: Vec<_> = english.iter().map(|(w, _)| (*w, first(Language::American, w))).collect();
    assert_eq!(got, english.map(|(w, r)| (w, r.to_string())));
    // All of them are right, and there are not too many to choose from.
    for (language, word) in [(Language::Indonesian, "penelitain"), (Language::British, "coloor")] {
        let all = s.suggest(language, word);
        assert!((1..=5).contains(&all.len()), "{all:?}");
        assert!(all.iter().all(|w| w.split(' ').all(|w| s.knows(language, w))), "{all:?}");
    }
}

#[test]
fn own_words_are_known_everywhere() {
    let s = Speller::default();
    assert!(!s.knows(Language::Indonesian, "blokjaringan"));
    s.learn("blokjaringan");
    s.learn("Zubaedi");
    for language in Language::ALL {
        for word in ["blokjaringan", "Blokjaringan", "Zubaedi", "Zubaedi's"] {
            assert!(s.knows(language, word), "{word}");
        }
        assert!(!s.knows(language, "zubaedi"));
    }
    assert!(s.knows(Language::Indonesian, "blokjaringannya"));
    assert_eq!(s.own_words(), ["blokjaringan", "Zubaedi"]);
    s.forget("blokjaringan");
    assert!(!s.knows(Language::Indonesian, "blokjaringan"));
    assert_eq!(s.own_words(), ["Zubaedi"]);
}

/// Only the part of a word that is wrong is pointed at.
#[test]
fn a_part_of_a_word_can_be_wrong() {
    let s = Speller::default();
    let wrong = |language, text: &str| {
        let found = s.check(language, &words(text), true);
        found.into_iter().map(|m| (m.word.from, m.word.to, m.word.text)).collect::<Vec<_>>()
    };
    assert_eq!(wrong(Language::American, "a well-knwon thing"), [(7, 12, "knwon".to_string())]);
    assert_eq!(wrong(Language::Indonesian, "sayur-mayur dan lauk-pauk"), []);
}

#[test]
fn a_word_said_twice_is_seen() {
    let s = Speller::default();
    let twice = |language, text: &str| -> Vec<(usize, usize)> {
        let found: Vec<Mistake> = s.check(language, &words(text), true);
        found.into_iter().filter(|m| m.again).map(|m| (m.word.from, m.word.to)).collect()
    };
    assert_eq!(twice(Language::American, "Paris in the the spring"), [(13, 16)]);
    assert_eq!(twice(Language::American, "The the end"), [(4, 7)]);
    assert_eq!(twice(Language::Indonesian, "buku itu yang  yang merah"), [(15, 19)]);
    // Some may be, and a sign between them makes it something else.
    assert_eq!(twice(Language::American, "She had had enough, and that that is, is. Duran Duran. The end, end"), []);
}

/// Words of another language are no mistakes where it shows that they are that.
#[test]
fn a_few_words_can_be_in_another_language() {
    let s = Speller::default();
    let wrong = |text: &str, apart: &[&str]| {
        let mut all = words(text);
        all.iter_mut().for_each(|w| w.apart = apart.contains(&w.text.as_str()));
        s.check(Language::Indonesian, &all, true).into_iter().map(|m| m.word.text).collect::<Vec<_>>()
    };
    let text = "Kami memakai machine learning untuk membaca teks.";
    assert_eq!(wrong(text, &[]), ["machine", "learning"]);
    assert_eq!(wrong(text, &["machine", "learning"]), Vec::<String>::new());
    assert_eq!(wrong("Kami memakai machne learning", &["machne", "learning"]), ["machne"]);
    // A quotation says so itself.
    assert_eq!(wrong("Ia berkata: this is the way we work, lalu pergi.", &[]), Vec::<String>::new());
}

#[test]
fn a_text_shows_what_language_it_is_in() {
    let s = Speller::default();
    let of = |tagged, text: &str| s.fit(&words(text)).language(Some(tagged));
    let indonesian = "Penelitian ini bertujuan untuk mengetahui pengaruh metode belajar terhadap hasil belajar siswa.";
    let english = "The purpose of this study is to find out how the way of teaching changes what they learn.";
    let french =
        "Le but de cette étude est de savoir comment la méthode influence les résultats des élèves dans la classe.";
    use Language::*;
    for tagged in Language::ALL {
        assert_eq!(of(tagged, indonesian), Speaks::This(Indonesian));
        assert_eq!(of(tagged, french), Speaks::Another);
        assert_eq!(of(tagged, "Bab 1"), Speaks::TooLittle);
    }
    assert_eq!([of(American, english), of(British, english)], [Speaks::This(American), Speaks::This(British)]);
    assert_eq!(of(Indonesian, english), Speaks::This(American));
    // A text with many mistakes stays in the language that it says.
    let bad = "Penelitan ini bertujaun untuk mengetahi pengruh metode belajr terhadp hasil siswa.";
    assert_eq!(of(American, bad), Speaks::This(Indonesian));
    // What is known of parts can be put together.
    let parts = ["Bab satu", "Latar belakang masalah", "Rumusan masalah"].map(|t| s.fit(&words(t)));
    assert_eq!(parts[0].language(Some(American)), Speaks::TooLittle);
    let whole = parts.into_iter().fold(Fit::default(), |a, b| a + b);
    assert_eq!(whole.language(Some(American)), Speaks::This(Indonesian));
}

/// Text in a language without a dictionary is often not in that at all.
#[test]
fn text_that_says_something_unknown_is_taken_for_what_it_plainly_is() {
    let s = Speller::default();
    let of = |text: &str| s.fit(&words(text)).language(None);
    use Language::*;
    assert_eq!(of("Rumah ini besar dan halamannya luas sekali."), Speaks::This(Indonesian));
    assert_eq!(of("The house is large and has a wide yard."), Speaks::This(American));
    assert_eq!(of("Das Haus ist groß und hat einen weiten Hof."), Speaks::Another);
    assert_eq!(of("Het huis is groot en heeft een ruime tuin."), Speaks::Another);
    assert_eq!(of("The house"), Speaks::TooLittle);
    assert!(Language::is_near("ms-MY") && !Language::is_near("de-DE"));
}

/// The fewer letters there are, the more a word is one in another language by chance.
#[test]
fn a_heading_is_in_the_usual_language_unless_it_is_plainly_not() {
    let s = Speller::default();
    let of = |usual, text: &str| s.fit(&words(text)).leaning(usual);
    use Language::*;
    assert_eq!(of(British, "Kata pengantar"), Indonesian);
    assert_eq!(of(Indonesian, "Introduction"), American);
    assert_eq!(
        [of(British, "teh"), of(American, "teh cat"), of(Indonesian, "form ini")],
        [British, American, Indonesian]
    );
}
