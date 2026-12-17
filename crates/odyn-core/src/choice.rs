//! The model and the thinking level that the master picks for an agent it starts.

use serde::{Deserialize, Serialize};

/// The aliases of `claude --model`. Each one names the newest model of its kind.
pub const MODELS: [&str; 4] = ["haiku", "sonnet", "opus", "fable"];
/// The levels of `claude --effort`.
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// Empty fields leave Claude Code's own default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

impl Choice {
    /// Only the known words pass, because they go onto Claude Code's command line.
    pub fn checked(model: Option<&str>, effort: Option<&str>) -> Result<Self, String> {
        let pick = |value: Option<&str>, known: &[&str], what: &str| {
            let Some(value) = value else { return Ok(None) };
            let value = value.trim().to_ascii_lowercase();
            if known.contains(&value.as_str()) {
                Ok(Some(value))
            } else {
                Err(format!("The {what} must be one of: {}.", known.join(", ")))
            }
        };
        Ok(Self {
            model: pick(model, &MODELS, "model")?,
            effort: pick(effort, &EFFORTS, "effort")?,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.model.is_none() && self.effort.is_none()
    }

    /// The options of Claude Code's command line.
    pub fn args(&self) -> Vec<&str> {
        let model = self.model.iter().flat_map(|model| ["--model", model]);
        let effort = self.effort.iter().flat_map(|effort| ["--effort", effort]);
        model.chain(effort).collect()
    }
}
