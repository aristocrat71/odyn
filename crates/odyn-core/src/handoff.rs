//! The handoff: a short note from a master that is about to be replaced, for the next one.
//! It is the next master's first prompt, so its size is capped.

pub const MOST_WORDS: usize = 250;
pub const MOST_CHARS: usize = 2000;

/// The handoff as the next master gets it, or the refusal that the old master reads.
pub fn checked(text: &str) -> Result<String, String> {
    let text = text.trim();
    let words = text.split_whitespace().count();
    if words == 0 {
        return Err("The handoff is empty.".into());
    }
    if words > MOST_WORDS || text.chars().count() > MOST_CHARS {
        return Err(format!(
            "The handoff has {words} words. Odyn takes at most {MOST_WORDS} words and \
             {MOST_CHARS} characters. Shorten it and run the command again."
        ));
    }
    Ok(text.to_string())
}

/// What Odyn types into the old master. `odyn` is the master's agent command.
pub fn request(odyn: &str) -> String {
    format!(
        "The owner starts a new master session in place of this one. Write a handoff for \
the next master, and give it with one command: {odyn} handoff '<text>'. Do not use the ' \
character in the text. Write 150 to {MOST_WORDS} words, as short lines, with only:
- the open agents, with their ids and states,
- the work in progress, with its branches,
- the decisions that wait for the owner,
- the preferences that the owner showed in this session.
No history and no finished work. Do not start, send to or close agents now."
    )
}

/// The first prompt of the next master.
pub fn first_prompt(handoff: &str) -> String {
    format!(
        "This is a new master session. The master before you left this handoff. Check it \
with `list` before you act on it, then wait for the owner.\n\n{handoff}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handoff_is_trimmed_and_capped_in_words_and_characters() {
        assert_eq!(
            checked("  ash: working on fix-login \n"),
            Ok("ash: working on fix-login".into())
        );
        assert!(checked(" \n ").is_err());
        let most = vec!["word"; MOST_WORDS].join(" ");
        assert_eq!(checked(&most), Ok(most.clone()));
        let refused = checked(&format!("{most} more")).unwrap_err();
        assert!(refused.contains("251 words"), "{refused}");
        assert!(checked(&"x".repeat(MOST_CHARS + 1)).is_err());
    }

    #[test]
    fn the_request_names_the_command_and_the_first_prompt_holds_the_handoff() {
        let asked = request("/Odyn/odyn-cli agent");
        assert!(
            asked.contains("/Odyn/odyn-cli agent handoff '<text>'"),
            "{asked}"
        );
        assert!(asked.contains(&MOST_WORDS.to_string()));
        assert!(first_prompt("ash: on fix-login").ends_with("\n\nash: on fix-login"));
    }
}
