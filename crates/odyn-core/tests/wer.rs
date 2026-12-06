//! The word error rate, and how texts are made plain before they are compared.

use odyn_core::speech::wer::{Errors, compare, words};

fn count(said: &str, heard: &str) -> (usize, usize) {
    let errors = compare(said, heard);
    (errors.wrong, errors.said)
}

#[test]
fn case_and_punctuation_do_not_count() {
    assert_eq!(words("Don't open Main.rs!"), ["dont", "open", "main", "rs"]);
    assert_eq!(
        words("  odyn-core,\tsrc/lib.rs "),
        ["odyn", "core", "src", "lib", "rs"]
    );
    assert_eq!(words("É, naïve"), ["é", "naïve"]);
    assert!(words(" ?! ").is_empty());
    assert_eq!(count("Run cargo test.", "run, Cargo test"), (0, 3));
}

#[test]
fn small_numbers_are_their_words_and_others_stay() {
    assert_eq!(words("session 2"), words("session two"));
    assert_eq!(words("0 and 20"), ["zero", "and", "twenty"]);
    assert_eq!(
        words("port 8080, 21 times"),
        ["port", "8080", "21", "times"]
    );
    assert_eq!(count("pull request forty two", "pull request 42"), (2, 4));
}

#[test]
fn each_changed_missing_or_added_word_is_one_error() {
    assert_eq!(count("open the file", "open a file"), (1, 3));
    assert_eq!(count("open the file", "open file"), (1, 3));
    assert_eq!(count("open the file", "open the big file"), (1, 3));
    assert_eq!(count("run bun test now", "ran bun now please"), (3, 4));
    assert_eq!(count("a b c d", "b c d a"), (2, 4));
}

#[test]
fn empty_texts() {
    assert_eq!(count("open the file", ""), (3, 3));
    assert_eq!(count("", "open the file"), (3, 0));
    assert_eq!(count("", ""), (0, 0));
    assert_eq!(compare("", "").rate(), 0.0);
    assert_eq!(compare("", "two words").rate(), 2.0);
}

#[test]
fn the_rate_is_wrong_words_for_each_word_said() {
    assert_eq!(
        compare("one two three four", "one two three for").rate(),
        0.25
    );
    assert_eq!(compare("yes", "yes yes yes").rate(), 2.0);
}

#[test]
fn the_rate_of_a_set_weighs_each_text_by_its_words() {
    let texts = [("a b c d e f g h", "a b c d e f g h"), ("stop", "stock")];
    let set: Errors = texts.iter().map(|(said, heard)| compare(said, heard)).sum();
    assert_eq!(set, Errors { wrong: 1, said: 9 });
    assert!((set.rate() - 1.0 / 9.0).abs() < 1e-12);
}
