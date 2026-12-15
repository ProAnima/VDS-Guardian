//! The one place that turns the system clock into a [`Timestamp`].

use crate::{IdentifierError, Timestamp};
use std::time::{SystemTime, UNIX_EPOCH};

impl Timestamp {
    /// The current UTC time, to the second.
    pub fn now() -> Result<Self, IdentifierError> {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| IdentifierError::InvalidTimestamp)?
            .as_secs();
        Self::from_unix_seconds(seconds)
    }

    /// Seconds since the Unix epoch as a `YYYY-MM-DDTHH:MM:SSZ` timestamp.
    pub fn from_unix_seconds(seconds: u64) -> Result<Self, IdentifierError> {
        let days =
            i64::try_from(seconds / 86_400).map_err(|_| IdentifierError::InvalidTimestamp)?;
        let (year, month, day) = civil_date(days);
        let day_seconds = seconds % 86_400;
        Self::parse(format!(
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
            day_seconds / 3_600,
            (day_seconds / 60) % 60,
            day_seconds % 60
        ))
    }
}

/// Days since 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's algorithm).
fn civil_date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    (
        y + i64::from(mp >= 10),
        u32::try_from(mp + if mp < 10 { 3 } else { -9 }).unwrap_or(1),
        u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_seconds_format_as_utc_timestamps() -> Result<(), IdentifierError> {
        assert_eq!(
            Timestamp::from_unix_seconds(0)?.as_str(),
            "1970-01-01T00:00:00Z"
        );
        assert_eq!(
            Timestamp::from_unix_seconds(1_765_800_000)?.as_str(),
            "2025-12-15T12:00:00Z"
        );
        assert_eq!(
            Timestamp::from_unix_seconds(951_782_400)?.as_str(),
            "2000-02-29T00:00:00Z"
        );
        Ok(())
    }

    #[test]
    fn now_is_a_valid_timestamp() -> Result<(), IdentifierError> {
        assert_eq!(Timestamp::now()?.as_str().len(), 20);
        Ok(())
    }
}
