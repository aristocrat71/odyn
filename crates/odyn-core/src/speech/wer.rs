//! The word error rate. Both texts are made plain first: lower case, no apostrophes,
//! every other sign a space, and the numbers 0 to 20 as their words.

use std::iter::Sum;
use std::ops::Add;

const NUMBERS: [&str; 21] = [
    "zero",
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
    "twenty",
];

/// The words of a text, made plain for the comparison.
pub fn words(text: &str) -> Vec<String> {
    let kept = text.to_lowercase().replace(['\'', '’'], "");
    let spaced = kept.replace(|c: char| !c.is_alphanumeric(), " ");
    let number = |word: &str| word.parse::<usize>().ok().and_then(|n| NUMBERS.get(n));
    let plain = |word: &str| number(word).map_or_else(|| word.to_string(), |n| n.to_string());
    spaced.split_whitespace().map(plain).collect()
}

/// The count behind a word error rate. Counts of several texts add up to the count of the set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Errors {
    /// Words that were changed, left out, or put in.
    pub wrong: usize,
    /// Words in what was said.
    pub said: usize,
}

impl Errors {
    /// Wrong words for each word said. It is above 1 when many words were put in.
    pub fn rate(&self) -> f64 {
        self.wrong as f64 / self.said.max(1) as f64
    }
}

impl Add for Errors {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            wrong: self.wrong + other.wrong,
            said: self.said + other.said,
        }
    }
}

impl Sum for Errors {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::default(), Add::add)
    }
}

/// Compares what the model heard with what was said, word by word.
pub fn compare(said: &str, heard: &str) -> Errors {
    let (said, heard) = (words(said), words(heard));
    // The Levenshtein distance over words, one row at a time.
    let mut row: Vec<usize> = (0..=heard.len()).collect();
    for (i, word) in said.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, other) in heard.iter().enumerate() {
            let changed = corner + usize::from(word != other);
            corner = row[j + 1];
            row[j + 1] = changed.min(corner + 1).min(row[j] + 1);
        }
    }
    Errors {
        wrong: row[heard.len()],
        said: said.len(),
    }
}
