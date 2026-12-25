//! What Britain and America spell differently. Each dictionary lacks words that the other one has, and only these are
//! wrong on the other side.

/// Parts of words, as in Britain and as in America.
const PARTS: [(&str, &str); 25] = [
    ("our", "or"),
    ("is", "iz"),
    ("ys", "yz"),
    ("tre", "ter"),
    ("bre", "ber"),
    ("ence", "ense"),
    ("ae", "e"),
    ("oe", "e"),
    ("ould", "old"),
    ("tyre", "tire"),
    ("sulph", "sulf"),
    ("plough", "plow"),
    ("sceptic", "skeptic"),
    ("gramme", "gram"),
    ("practis", "practic"),
    ("chequ", "check"),
    ("kerb", "curb"),
    ("storey", "story"),
    ("ogue", "og"),
    ("ller", "ler"),
    ("lled", "led"),
    ("lling", "ling"),
    ("aluminium", "aluminum"),
    ("jewellery", "jewelry"),
    ("manoeuvr", "maneuver"),
];

/// America writes them like Britain too.
const BOTH: [&str; 6] = ["theatre", "ogue", "lled", "ller", "lling", "gramme"];

/// A word as it would be with one part of it from the other side.
fn others(word: &str, american: bool) -> impl Iterator<Item = String> + '_ {
    PARTS.iter().flat_map(move |(britain, america)| {
        let (from, to) = if american { (britain, america) } else { (america, britain) };
        word.match_indices(from).map(move |(n, _)| format!("{}{to}{}", &word[..n], &word[n + from.len()..]))
    })
}

/// Whether a word that only Britain has is spelled in a way that is wrong in America.
pub(crate) fn is_british(word: &str, in_america: impl Fn(&str) -> bool) -> bool {
    !BOTH.iter().any(|b| word.contains(b)) && others(word, true).any(|w| in_america(&w))
}

/// Whether a word that only America has is spelled in a way that is wrong in Britain. There `-ize` is right too.
pub(crate) fn is_american(word: &str, in_britain: impl Fn(&str) -> bool) -> bool {
    others(word, false).any(|w| in_britain(&w) && w != word.replace("iz", "is"))
}
