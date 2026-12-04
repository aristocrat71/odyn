//! UTC timestamps that travel as RFC 3339 text, for example `2026-12-04T10:15:00Z`.

use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser};
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

/// A moment in time, always held in UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(OffsetDateTime);

impl Timestamp {
    /// The current time.
    pub fn now() -> Self {
        Self(OffsetDateTime::now_utc())
    }
}

impl FromStr for Timestamp {
    type Err = time::error::Parse;

    /// Parses RFC 3339 text. A time with another offset is converted to UTC.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let parsed = OffsetDateTime::parse(s, &Rfc3339)?;
        Ok(Self(parsed.to_offset(UtcOffset::UTC)))
    }
}

impl Serialize for Timestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let text = self.0.format(&Rfc3339).map_err(ser::Error::custom)?;
        serializer.serialize_str(&text)
    }
}

impl<'de> Deserialize<'de> for Timestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_utc_with_a_z_suffix() {
        let at: Timestamp = "2026-12-04T10:15:00Z".parse().unwrap();
        assert_eq!(
            serde_json::to_string(&at).unwrap(),
            r#""2026-12-04T10:15:00Z""#
        );
    }

    #[test]
    fn converts_other_offsets_to_utc() {
        let at: Timestamp = "2026-12-04T15:45:00+05:30".parse().unwrap();
        assert_eq!(
            serde_json::to_string(&at).unwrap(),
            r#""2026-12-04T10:15:00Z""#
        );
    }

    #[test]
    fn now_survives_json_round_trip() {
        let at = Timestamp::now();
        let json = serde_json::to_string(&at).unwrap();
        assert_eq!(serde_json::from_str::<Timestamp>(&json).unwrap(), at);
    }

    #[test]
    fn rejects_text_that_is_not_rfc_3339() {
        assert!("04/12/2026".parse::<Timestamp>().is_err());
    }
}
