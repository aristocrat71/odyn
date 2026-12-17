//! The rules for the names of projects and sessions. A name is unique in its scope:
//! a project among the projects, a session among the sessions of its project.

use std::fmt;
use std::path::Path;

/// The longest name, in characters.
pub const MAX_CHARS: usize = 24;

/// The name of a new session, until Claude Code gives its conversation a title.
pub const UNTITLED: &str = "Untitled";

/// The names that older versions of Odyn gave new sessions. Saved sessions can still have
/// them, so the talk bar knows how they sound.
pub const TREE_NAMES: [&str; 14] = [
    "ash", "birch", "cedar", "elm", "fir", "oak", "pine", "hazel", "rowan", "yew", "alder",
    "larch", "maple", "willow",
];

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

fn is_taken(name: &str, taken: &[&str]) -> bool {
    taken.iter().any(|other| same(other, name))
}

/// The name of a new session: "Untitled", or with the first free number, "Untitled 2".
pub fn for_session(taken: &[&str]) -> String {
    let numbered = (2..).map(|n| format!("{UNTITLED} {n}"));
    let mut names = std::iter::once(UNTITLED.to_owned()).chain(numbered);
    names.find(|name| !is_taken(name, taken)).expect("endless")
}

/// The name of a new shell: "Terminal 1", or the first free number after it.
pub fn for_shell(taken: &[&str]) -> String {
    let mut names = (1..).map(|n| format!("Terminal {n}"));
    names.find(|name| !is_taken(name, taken)).expect("endless")
}

/// The name of a new project: the last part of its folder, without forbidden characters.
/// When that name is in use, it gets the first free number: "odyn-2", "odyn-3".
pub fn for_project(folder: &Path, taken: &[&str]) -> String {
    let last = folder.file_name().unwrap_or_default().to_string_lossy();
    let kept: String = last.chars().filter(|c| allowed(*c)).collect();
    let cut: String = kept.trim().chars().take(MAX_CHARS).collect();
    let base = clean(&cut).unwrap_or_else(|_| "project".into());
    let numbered = (2..).map(|n| {
        let suffix = format!("-{n}");
        let room = MAX_CHARS - suffix.len();
        let head: String = base.chars().take(room).collect();
        format!("{}{suffix}", head.trim_end())
    });
    let mut names = std::iter::once(base.clone()).chain(numbered);
    names.find(|name| !is_taken(name, taken)).expect("endless")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_session_is_untitled_with_the_first_free_number() {
        assert_eq!(for_session(&[]), "Untitled");
        assert_eq!(for_session(&["untitled"]), "Untitled 2");
        assert_eq!(for_session(&["Untitled", "Untitled 3"]), "Untitled 2");
        assert_eq!(for_session(&["Untitled", "Untitled 2"]), "Untitled 3");
        assert_eq!(for_session(&["ash", "Fix login bug"]), "Untitled");
        assert!(clean(UNTITLED).as_deref() == Ok(UNTITLED));
    }

    #[test]
    fn a_new_shell_is_a_terminal_with_the_first_free_number() {
        assert_eq!(for_shell(&[]), "Terminal 1");
        assert_eq!(for_shell(&["terminal 1", "Terminal 3"]), "Terminal 2");
        assert_eq!(for_shell(&["Untitled"]), "Terminal 1");
    }

    #[test]
    fn a_project_is_named_after_the_last_part_of_its_folder() {
        assert_eq!(
            for_project(Path::new("/Users/owner/code/odyn"), &[]),
            "odyn"
        );
        assert_eq!(for_project(Path::new("/code/Tablo/"), &[]), "Tablo");
        assert_eq!(
            for_project(Path::new("/code/my site (old)!"), &[]),
            "my site old"
        );
        assert_eq!(for_project(Path::new("/"), &[]), "project");
        assert_eq!(for_project(Path::new("/code/@@@"), &[]), "project");
        let long = for_project(Path::new(&format!("/code/{}", "a".repeat(40))), &[]);
        assert_eq!(long, "a".repeat(MAX_CHARS));
    }

    #[test]
    fn two_projects_with_the_same_folder_name_get_different_names() {
        let folder = Path::new("/work/api");
        assert_eq!(for_project(folder, &["api"]), "api-2");
        assert_eq!(for_project(folder, &["API", "api-2"]), "api-3");
        let long = "a".repeat(MAX_CHARS);
        let second = for_project(Path::new(&format!("/code/{long}")), &[&long]);
        assert_eq!(second, format!("{}-2", "a".repeat(MAX_CHARS - 2)));
        assert_eq!(clean(&second), Ok(second.clone()));
    }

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
