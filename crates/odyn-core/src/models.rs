//! The model and effort that the owner sets for the master, and for each kind of task
//! that the master hands out.

use serde::{Deserialize, Serialize};

use crate::choice::Choice;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pick {
    pub model: String,
    pub effort: String,
}

impl Pick {
    fn new(model: &str, effort: &str) -> Self {
        let (model, effort) = (model.into(), effort.into());
        Self { model, effort }
    }

    pub fn choice(&self) -> Choice {
        let (model, effort) = (Some(self.model.clone()), Some(self.effort.clone()));
        Choice { model, effort }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Models {
    pub master: Pick,
    pub quick: Pick,
    pub analysis: Pick,
    pub major: Pick,
    pub critical: Pick,
}

/// The owner's rules: haiku for lookups, opus medium for routine work, opus high for the rest.
impl Default for Models {
    fn default() -> Self {
        Self {
            master: Pick::new("opus", "medium"),
            quick: Pick::new("haiku", "medium"),
            analysis: Pick::new("opus", "medium"),
            major: Pick::new("opus", "high"),
            critical: Pick::new("opus", "high"),
        }
    }
}

/// Each kind of task, as the master's instructions name it, with examples.
pub const TASKS: [(&str, &str); 4] = [
    (
        "Quick analysis tasks",
        "lookups, \"where is X\" and \"what does Y do\"",
    ),
    (
        "Major analysis and small code changes",
        "routine code changes, explaining a flow over several files, reviewing a change, a contained fix or a small feature on a known branch",
    ),
    (
        "Major code changes",
        "harder building, fixing and refactoring over several files",
    ),
    (
        "Critical code changes",
        "hard bugs, wide changes and design work",
    ),
];

impl Models {
    /// The same values in lower case, or a sentence that names the row with a wrong value.
    pub fn checked(&self) -> Result<Self, String> {
        let check = |pick: &Pick, row: &str| {
            let choice = Choice::checked(Some(&pick.model), Some(&pick.effort))
                .map_err(|sentence| format!("{row}: {sentence}"))?;
            Ok::<_, String>(Pick {
                model: choice.model.unwrap_or_default(),
                effort: choice.effort.unwrap_or_default(),
            })
        };
        Ok(Self {
            master: check(&self.master, "Master")?,
            quick: check(&self.quick, TASKS[0].0)?,
            analysis: check(&self.analysis, TASKS[1].0)?,
            major: check(&self.major, TASKS[2].0)?,
            critical: check(&self.critical, TASKS[3].0)?,
        })
    }

    /// The picks of the kinds of task, in the order of `TASKS`.
    pub fn tasks(&self) -> [&Pick; 4] {
        [&self.quick, &self.analysis, &self.major, &self.critical]
    }
}
