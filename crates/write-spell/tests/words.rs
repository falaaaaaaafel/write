//! Which words of a text are looked up.
use write_spell::words;

fn of(text: &str) -> Vec<String> {
    let all: Vec<char> = text.chars().collect();
    let found = words(text);
    // Each is where it says.
    for w in &found {
        let there: String = all[w.from..w.to].iter().filter(|c| **c != '\u{AD}').collect();
        assert_eq!(there.replace('’', "'").replace('\u{2011}', "-"), w.text);
    }
    found.into_iter().map(|w| w.text).collect()
}

#[test]
fn words_stand_between_spaces_and_signs() {
    assert_eq!(of("Two words, “three” (four)…five."), ["Two", "words", "three", "four", "five"]);
    assert_eq!(of("dan/atau selesai.Kemudian lagi"), ["dan", "atau", "selesai", "Kemudian", "lagi"]);
    assert_eq!(
        of("don’t rock ’n’ roll, dogs' x-ray rumah\u{2011}rumah"),
        ["don't", "rock", "roll", "dogs", "x-ray", "rumah-rumah"]
    );
    assert_eq!(of("per\u{AD}usahaan e\u{301}tude"), ["perusahaan", "e\u{301}tude"]);
}

#[test]
fn it_is_known_where_a_sentence_begins() {
    let first: Vec<String> = words("One two. Three “four” five! (Six) seven: eight")
        .into_iter()
        .filter(|w| w.first)
        .map(|w| w.text)
        .collect();
    assert_eq!(first, ["One", "Three", "Six", "eight"]);
}

#[test]
fn what_is_no_word_is_left_alone() {
    assert_eq!(of("H2O abad ke-19, 1990-an, COVID-19 5kg"), ["abad"]);
    assert_eq!(of("NATO CPUs PBB's I a"), Vec::<String>::new());
    assert_eq!(of("see https://example.com/a-b, www.example.com or me@example.com."), ["see", "or"]);
    assert_eq!(of("kompas.com/berita, notes.txt C:\\Users\\me /usr/local/bin ~/notes my_name"), Vec::<String>::new());
    assert_eq!(of("Dr. Budi, S.Pd., M.Si. a.n. ketua, e.g. this"), ["Dr", "Budi", "ketua", "this"]);
    assert_eq!(of("слово 漢字 word"), ["word"]);
}

#[test]
fn arabic_words_in_latin_letters_are_left_alone() {
    // No English or Indonesian word is written with these letters.
    assert_eq!(of("kitab Ṣaḥīḥ al-Bukhārī dan Qurʾān, sharīʿa, ġarīb, ḏikr"), ["kitab", "dan"]);
    assert_eq!(of("s\u{323}ala\u{304}t itu"), ["itu"]);
    assert_eq!(of("żikir, šams, Żulhijjah itu"), ["itu"]);
    // Those that other words in English have are looked up.
    assert_eq!(of("naïve café"), ["naïve", "café"]);
}

#[test]
fn the_same_word_again_is_known() {
    let again = |text: &str| -> Vec<usize> { words(text).into_iter().filter(|w| w.again).map(|w| w.from).collect() };
    assert_eq!(again("in the the the end"), [7, 11]);
    assert_eq!(again("The the end, end the - the"), [4]);
}
