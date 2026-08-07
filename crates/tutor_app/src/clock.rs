use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tutor_core::TimestampMillis;

/// Monotonic prompt timer with explicit excluded intervals for pause/guide use.
#[derive(Debug, Clone)]
pub(crate) struct PromptClock {
    started: Instant,
    excluded: Duration,
    exclusion_started: Option<Instant>,
}

impl Default for PromptClock {
    fn default() -> Self {
        Self::new()
    }
}

impl PromptClock {
    pub(crate) fn new() -> Self {
        Self {
            started: Instant::now(),
            excluded: Duration::ZERO,
            exclusion_started: None,
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::new();
    }

    pub(crate) fn exclude(&mut self, excluded: bool) {
        match (excluded, self.exclusion_started) {
            (true, None) => self.exclusion_started = Some(Instant::now()),
            (false, Some(started)) => {
                self.excluded = self.excluded.saturating_add(started.elapsed());
                self.exclusion_started = None;
            }
            _ => {}
        }
    }

    pub(crate) fn active_millis(&self) -> u64 {
        let open = self
            .exclusion_started
            .map_or(Duration::ZERO, |at| at.elapsed());
        let active = self
            .started
            .elapsed()
            .saturating_sub(self.excluded.saturating_add(open));
        u64::try_from(active.as_millis()).unwrap_or(u64::MAX)
    }
}

pub(crate) fn wall_clock_now() -> TimestampMillis {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis());
    TimestampMillis::new(i64::try_from(millis).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_clock_is_representable() {
        assert!(wall_clock_now().get() > 0);
    }
}
