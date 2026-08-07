//! Clock-independent timestamp value types.

use serde::{Deserialize, Serialize};

/// A Unix timestamp in milliseconds supplied by the application boundary.
///
/// Domain algorithms never consult a system clock.  This makes review
/// scheduling and reducer tests deterministic.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct TimestampMillis(i64);

impl TimestampMillis {
    /// Creates a timestamp from milliseconds since the Unix epoch.
    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    /// Returns milliseconds since the Unix epoch.
    pub const fn get(self) -> i64 {
        self.0
    }

    /// Adds a non-negative duration, saturating at the timestamp range.
    pub fn saturating_add(self, duration_ms: u64) -> Self {
        let duration = i64::try_from(duration_ms).unwrap_or(i64::MAX);
        Self(self.0.saturating_add(duration))
    }

    /// Returns elapsed milliseconds when `self` is not earlier than `earlier`.
    pub fn elapsed_since(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0).try_into().unwrap_or(0)
    }
}

impl From<i64> for TimestampMillis {
    fn from(value: i64) -> Self {
        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::TimestampMillis;

    #[test]
    fn timestamp_arithmetic_saturates() {
        assert_eq!(TimestampMillis::new(10).saturating_add(5).get(), 15);
        assert_eq!(
            TimestampMillis::new(i64::MAX - 1).saturating_add(100).get(),
            i64::MAX
        );
    }
}
