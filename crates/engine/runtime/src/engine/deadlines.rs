//! What the engine does without a command, on time: the engine loop waits
//! for the next of these as one timer.
use tokio::time::Instant;

/// What is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Due {
    /// The calibration pattern nobody set again is cleared.
    Calibration,
    /// The tried processing nobody tried again or saved is dropped.
    Trial,
}

impl Due {
    /// Wait for the earliest expiry. Calibration wins a tie. Without an expiry, wait indefinitely.
    pub(super) async fn next(calibration: Option<Instant>, trial: Option<Instant>) -> Self {
        let (at, due) = match (calibration, trial) {
            (Some(calibration), Some(trial)) if trial < calibration => (trial, Self::Trial),
            (Some(at), _) => (at, Self::Calibration),
            (None, Some(at)) => (at, Self::Trial),
            (None, None) => return std::future::pending().await,
        };
        tokio::time::sleep_until(at).await;
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// The earliest is due first, at its time; a tie goes to the first in
    /// order; none never is. Seconds from each case's start, by
    /// calibration, trial and again.
    #[tokio::test(start_paused = true)]
    async fn the_earliest_deadline_is_due() {
        let cases = [
            ((Some(10), Some(5)), Due::Trial, 5),
            ((Some(3), Some(5)), Due::Calibration, 3),
            ((None, Some(2)), Due::Trial, 2),
            ((Some(2), None), Due::Calibration, 2),
            ((Some(4), Some(4)), Due::Calibration, 4),
        ];
        for ((calibration, trial), expected, seconds) in cases {
            let start = Instant::now();
            let at = |seconds: Option<u64>| seconds.map(|s| start + Duration::from_secs(s));
            assert_eq!(Due::next(at(calibration), at(trial)).await, expected);
            assert_eq!(start.elapsed(), Duration::from_secs(seconds));
        }
        let now = Instant::now();
        let earlier = Some(now - Duration::from_secs(2));
        let later = Some(now - Duration::from_secs(1));
        assert_eq!(Due::next(later, earlier).await, Due::Trial);
        assert_eq!(Due::next(earlier, later).await, Due::Calibration);
        let none = tokio::time::timeout(Duration::from_secs(3600), Due::next(None, None));
        assert!(none.await.is_err(), "no deadline is never due");
    }
}
