use std::ops::RangeInclusive;
use unicode_normalization::UnicodeNormalization;

const MAX_WORD: usize = 24;
const TYPO_PREFIX: usize = 7;
const FULLWIDTH_OFFSET: u32 = 0xfee0;

pub const ARTICLES: [&str; 12] = [
    "the", "a", "an", "der", "die", "das", "le", "la", "les", "el", "los", "las",
];

const FOLDED: [(&str, char); 20] = [
    ("áàâäãåąÁÀÂÄÃÅĄāĀăĂæÆ", 'a'),
    ("éèêëęěÉÈÊËĘĚēėĒĖ", 'e'),
    ("íìîïÍÌÎÏīįĪĮıİ", 'i'),
    ("óòôöõøÓÒÔÖÕØōŌőŐ", 'o'),
    ("úùûüůÚÙÛÜŮūųŪŲűŰ", 'u'),
    ("ñńňÑŃŇņŅ", 'n'),
    ("çćčÇĆČ", 'c'),
    ("ýÿÝ", 'y'),
    ("ßšśŠŚșȘşŞ", 's'),
    ("žźżŽŹŻ", 'z'),
    ("łľĺŁĽĹļĻ", 'l'),
    ("řŕŘŔŗŖ", 'r'),
    ("ďĎđĐ", 'd'),
    ("ťŤțȚţŢ", 't'),
    ("ģĢğĞ", 'g'),
    ("ķĶ", 'k'),
    ("أإآٱ", 'ا'),
    ("ى", 'ي'),
    ("ة", 'ه'),
    ("Ёё", 'е'),
];
const IGNORED: [RangeInclusive<char>; 7] = [
    '\''..='\'',
    '’'..='’',
    '\u{300}'..='\u{36f}',
    '\u{591}'..='\u{5c7}',
    '\u{640}'..='\u{640}',
    '\u{64b}'..='\u{65f}',
    '\u{670}'..='\u{670}',
];
const UNSPACED: [RangeInclusive<char>; 7] = [
    '\u{3040}'..='\u{30fa}',
    '\u{30fc}'..='\u{30ff}',
    '\u{31f0}'..='\u{31ff}',
    '\u{3400}'..='\u{4dbf}',
    '\u{4e00}'..='\u{9fff}',
    '\u{f900}'..='\u{faff}',
    '\u{ff66}'..='\u{ff9f}',
];
const UNCHANGED: [RangeInclusive<char>; 5] = [
    '\u{ac00}'..='\u{d7a3}',
    '\u{900}'..='\u{97f}',
    '\u{c00}'..='\u{c7f}',
    '\u{5d0}'..='\u{5ea}',
    '\u{620}'..='\u{6d3}',
];
const CYRILLIC: RangeInclusive<char> = '\u{400}'..='\u{4ff}';
const GREEK: [RangeInclusive<char>; 2] = ['\u{370}'..='\u{3ff}', '\u{1f00}'..='\u{1fff}'];

fn is_in(ranges: &[RangeInclusive<char>], character: char) -> bool {
    ranges.iter().any(|range| range.contains(&character))
}

fn fold(character: char) -> Option<char> {
    let narrow = match character {
        '\u{ff01}'..='\u{ff5e}' => {
            char::from_u32(character as u32 - FULLWIDTH_OFFSET)?.to_ascii_lowercase()
        }
        _ => character.to_ascii_lowercase(),
    };
    if narrow.is_ascii() {
        return narrow.is_ascii_alphanumeric().then_some(narrow);
    }
    let folded = FOLDED.iter().find(|(set, _)| set.contains(character));
    if let Some(&(_, folded)) = folded {
        return Some(folded);
    }
    if CYRILLIC.contains(&character) {
        return character.to_lowercase().next();
    }
    if is_in(&GREEK, character) {
        let letter = character.nfd().next()?.to_lowercase().next()?;
        return letter.is_alphabetic().then_some(if letter == 'ς' {
            'σ'
        } else {
            letter
        });
    }
    is_in(&UNCHANGED, character).then_some(character)
}

/// Splits text into words like the catalogue's index: without case and accents, and in
/// pairs of characters where a script has no spaces.
pub fn words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut run: Vec<char> = Vec::new();
    for character in text
        .chars()
        .filter(|&character| !is_in(&IGNORED, character))
    {
        if is_in(&UNSPACED, character) {
            finish_word(&mut word, &mut words);
            run.push(character);
            continue;
        }
        finish_run(&mut run, &mut words);
        match fold(character) {
            Some(folded) => word.push(folded),
            None => finish_word(&mut word, &mut words),
        }
        if word.chars().count() >= MAX_WORD {
            finish_word(&mut word, &mut words);
        }
    }
    finish_run(&mut run, &mut words);
    finish_word(&mut word, &mut words);
    words
}

fn finish_word(word: &mut String, words: &mut Vec<String>) {
    if !word.is_empty() {
        words.push(std::mem::take(word));
    }
}

fn finish_run(run: &mut Vec<char>, words: &mut Vec<String>) {
    match run.as_slice() {
        [] => {}
        [single] => words.push(single.to_string()),
        pairs => words.extend(pairs.windows(2).map(|pair| pair.iter().collect())),
    }
    run.clear();
}

pub fn allowed_typos(word: &str) -> usize {
    match word.chars().count() {
        0..=3 => 0,
        4..=6 => 1,
        _ => 2,
    }
}

/// Hashes of the first characters of `word` without up to `removed` of them, as the
/// catalogue's index stores them.
pub fn typo_hashes(word: &str, removed: usize) -> Vec<u32> {
    let letters: Vec<char> = word.chars().take(TYPO_PREFIX).collect();
    let end = letters.len();
    let hash_without = |skipped: [usize; 2]| {
        let kept = letters.iter().zip(0..);
        let kept = kept.filter(|(_, index)| !skipped.contains(index));
        hash(&kept.map(|(letter, _)| letter).collect::<String>())
    };
    let pairs =
        (0..=end).flat_map(|first| (first..=end).map(move |second| [first, second]));
    let is_allowed = |[first, second]: &[usize; 2]| match removed {
        0 => *first == end,
        1 => *second == end,
        _ => true,
    };
    let mut hashes: Vec<u32> = pairs.filter(is_allowed).map(hash_without).collect();
    hashes.sort_unstable();
    hashes.dedup();
    hashes
}

pub fn hash(text: &str) -> u32 {
    let mix = |hash: u32, byte: u8| (hash ^ u32::from(byte)).wrapping_mul(16_777_619);
    text.bytes().fold(2_166_136_261, mix)
}

/// A word to compare many others with, after Hyyrö's bit-parallel algorithm: a bit for
/// each letter, so a whole column of the usual table is one number.
pub struct Pattern {
    length: usize,
    letters: Vec<char>,
    ascii: [u32; 128],
}

impl Pattern {
    pub fn new(word: &str) -> Pattern {
        let letters: Vec<char> = word.chars().take(MAX_WORD).collect();
        let mut ascii = [0; 128];
        for (index, &letter) in letters.iter().enumerate() {
            if letter.is_ascii() {
                ascii[letter as usize] |= 1 << index;
            }
        }
        Pattern {
            length: letters.len(),
            letters,
            ascii,
        }
    }

    /// The places of a letter in the word.
    fn places(&self, letter: char) -> u32 {
        if letter.is_ascii() {
            return self.ascii[letter as usize];
        }
        let places = self.letters.iter().enumerate();
        let places = places.filter(|(_, known)| **known == letter);
        places.fold(0, |places, (index, _)| places | 1 << index)
    }

    /// Edits, including swapped neighbours, that turn the word into the other, if they are
    /// not more than `allowed`.
    pub fn distance(&self, other: &str, allowed: usize) -> Option<usize> {
        let count = other.chars().count();
        if count.abs_diff(self.length) > allowed {
            return None;
        }
        if self.length == 0 {
            return Some(count);
        }
        let last = 1 << (self.length - 1);
        let (mut more, mut less) = (u32::MAX, 0);
        let (mut kept, mut previous) = (0, 0);
        let mut distance = self.length;
        for letter in other.chars() {
            let places = self.places(letter);
            let swapped = ((!kept & places) << 1) & previous;
            kept = ((places & more).wrapping_add(more) ^ more) | places | less | swapped;
            let right = less | !(kept | more);
            let left = kept & more;
            distance += usize::from(right & last != 0);
            distance -= usize::from(left & last != 0);
            let right = right << 1 | 1;
            more = left << 1 | !(kept | right);
            less = right & kept;
            previous = places;
        }
        Some(distance).filter(|&distance| distance <= allowed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_lose_case_accents_and_punctuation() {
        assert_eq!(words("Les Misérables: Ça!"), ["les", "miserables", "ca"]);
        assert_eq!(words("O'Brien’s ＡＢ１"), ["obriens", "ab1"]);
        assert_eq!(words("Ёлка Όμηρος"), ["елка", "ομηροσ"]);
        assert_eq!(
            words("ノルウェイ 村"),
            ["ノル", "ルウ", "ウェ", "ェイ", "村"]
        );
        assert_eq!(words(&"a".repeat(30)), ["a".repeat(24), "a".repeat(6)]);
    }

    /// The usual table, slow and simple.
    fn table_distance(left: &[char], right: &[char]) -> usize {
        let mut rows = vec![vec![0; right.len() + 1]; left.len() + 1];
        rows[0] = (0..=right.len()).collect();
        for i in 1..=left.len() {
            rows[i][0] = i;
            for j in 1..=right.len() {
                let replaced = usize::from(left[i - 1] != right[j - 1]);
                let edits = [
                    rows[i - 1][j - 1] + replaced,
                    rows[i - 1][j] + 1,
                    rows[i][j - 1] + 1,
                ];
                rows[i][j] = edits.into_iter().min().unwrap();
                let is_swapped = i > 1
                    && j > 1
                    && left[i - 1] == right[j - 2]
                    && left[i - 2] == right[j - 1];
                if is_swapped {
                    rows[i][j] = rows[i][j].min(rows[i - 2][j - 2] + 1);
                }
            }
        }
        rows[left.len()][right.len()]
    }

    #[test]
    fn distances_count_edits_and_swaps() {
        let distance = |one: &str, other| Pattern::new(one).distance(other, 3);
        assert_eq!(distance("poter", "potter"), Some(1));
        assert_eq!(distance("teh", "the"), Some(1));
        assert_eq!(distance("kitten", "sitting"), Some(3));
        assert_eq!(distance("", "ab"), Some(2));
        assert_eq!(distance("kitten", "mississippi"), None);
    }

    #[test]
    fn distances_are_those_of_the_table() {
        let mut seed = 7_u64;
        let mut random = |below: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) % below
        };
        for _ in 0..20_000 {
            let mut word = || -> Vec<char> {
                let length = random(MAX_WORD as u64 + 1);
                (0..length)
                    .map(|_| ['a', 'b', 'c', 'д', '村'][random(5) as usize])
                    .collect()
            };
            let (one, other) = (word(), word());
            let expected = table_distance(&one, &other);
            let [left, right] =
                [&one, &other].map(|word| word.iter().collect::<String>());
            let found = Pattern::new(&left).distance(&right, MAX_WORD);
            assert_eq!(found, Some(expected), "{left} {right}");
        }
    }

    #[test]
    fn typo_hashes_leave_out_up_to_two_letters() {
        let expected = |words: &[&str]| {
            let mut hashes: Vec<u32> = words.iter().map(|word| hash(word)).collect();
            hashes.sort_unstable();
            hashes
        };
        assert_eq!(typo_hashes("abc", 0), expected(&["abc"]));
        assert_eq!(typo_hashes("abc", 1), expected(&["abc", "bc", "ac", "ab"]));
        let two = ["abc", "bc", "ac", "ab", "a", "b", "c"];
        assert_eq!(typo_hashes("abc", 2), expected(&two));
        assert_eq!(typo_hashes("abcdefghij", 0), expected(&["abcdefg"]));
    }
}
