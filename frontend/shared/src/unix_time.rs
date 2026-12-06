//! RFC 3339 UTC from a unix second. Uses jiff. Not chrono.

use jiff::Timestamp;

/// RFC 3339 UTC for a unix timestamp in seconds, or None if out of range.
pub fn unix_rfc3339(unix_seconds: i64) -> Option<String> {
    Timestamp::from_second(unix_seconds)
        .ok()
        .map(|ts| ts.to_string())
}
