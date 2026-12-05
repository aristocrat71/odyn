//! The rules for the names of projects and sessions. A name is unique in its scope:
//! a project among the projects, a session among the sessions of its project.

use std::fmt;

/// The longest name, in characters.
pub const MAX_CHARS: usize = 24;

/// Why a name is refused. The text of each is a sentence for the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong,
    Forbidden(char),
    Taken(String),
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "A name cannot be empty."),
            Self::TooLong => write!(f, "A name can have at most {MAX_CHARS} characters."),
            Self::Forbidden(c) => write!(
                f,
                "A name cannot contain {c:?}. Use letters, digits, spaces, '-', '_' and '.'."
            ),
            Self::Taken(name) => write!(f, "The name {name} is already in use."),
        }
    }
}

impl std::error::Error for NameError {}

fn allowed(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.')
}

/// The name as it is stored: no space at the ends, and one space between words.
pub fn clean(raw: &str) -> Result<String, NameError> {
    let name = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if let Some(c) = name.chars().find(|c| !allowed(*c)) {
        return Err(NameError::Forbidden(c));
    }
    if name.chars().count() > MAX_CHARS {
        return Err(NameError::TooLong);
    }
    Ok(name)
}

/// True when two names are the same for the owner: upper and lower case do not count.
pub fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Cleans `raw` and refuses it when one of `taken` is the same name.
pub fn checked(raw: &str, taken: &[&str]) -> Result<String, NameError> {
    let name = clean(raw)?;
    match taken.iter().any(|other| same(other, &name)) {
        true => Err(NameError::Taken(name)),
        false => Ok(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_loses_the_space_around_it_and_keeps_one_space_between_words() {
        assert_eq!(clean("  ash "), Ok("ash".into()));
        assert_eq!(clean("api \t  server"), Ok("api server".into()));
        assert_eq!(clean("Odyn"), Ok("Odyn".into()));
    }

    #[test]
    fn letters_digits_and_four_marks_are_allowed() {
        for name in ["odyn-core", "my_site.v2", "übung 3", "木"] {
            assert_eq!(clean(name), Ok(name.into()));
        }
        for (name, bad) in [
            ("a/b", '/'),
            ("ash!", '!'),
            ("a\u{7}b", '\u{7}'),
            ("~x", '~'),
        ] {
            assert_eq!(clean(name), Err(NameError::Forbidden(bad)));
        }
    }

    #[test]
    fn an_empty_name_and_a_long_name_are_refused() {
        assert_eq!(clean(""), Err(NameError::Empty));
        assert_eq!(clean(" \n\t "), Err(NameError::Empty));
        assert_eq!(clean(&"a".repeat(MAX_CHARS)), Ok("a".repeat(MAX_CHARS)));
        assert_eq!(clean(&"a".repeat(MAX_CHARS + 1)), Err(NameError::TooLong));
        // The limit counts characters, not bytes.
        assert_eq!(clean(&"ü".repeat(MAX_CHARS)), Ok("ü".repeat(MAX_CHARS)));
    }

    #[test]
    fn a_taken_name_is_refused_whatever_its_case() {
        let taken = ["ash", "Birch"];
        assert_eq!(checked("cedar", &taken), Ok("cedar".into()));
        for raw in ["ash", " ASH ", "birch", "BIRCH"] {
            let name = clean(raw).unwrap();
            assert_eq!(checked(raw, &taken), Err(NameError::Taken(name)));
        }
        assert_eq!(checked("a!", &taken), Err(NameError::Forbidden('!')));
    }

    #[test]
    fn every_refusal_is_a_sentence() {
        let taken = NameError::Taken("ash".into());
        assert_eq!(taken.to_string(), "The name ash is already in use.");
        for error in [
            NameError::Empty,
            NameError::TooLong,
            NameError::Forbidden('/'),
        ] {
            assert!(error.to_string().ends_with('.'));
        }
    }
}
