//! Scheduling is independent of the Windows transport.
use std::time::Duration;
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Wait { sleep: Duration, next_due: Duration },
    Reconnect,
}
/// A late frame starts a fresh schedule; a gap over three seconds resets USB.
pub fn after_frame(now: Duration, due: Duration, period: Duration) -> Decision {
    let next = due.saturating_add(period);
    if now.saturating_sub(next) > Duration::from_secs(3) {
        return Decision::Reconnect;
    }
    Decision::Wait { sleep: next.saturating_sub(now).max(Duration::from_millis(1)), next_due: next.max(now) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pacing() {
        let ms = Duration::from_millis;
        assert_eq!(after_frame(ms(20), ms(0), ms(100)), Decision::Wait { sleep: ms(80), next_due: ms(100) });
        assert_eq!(after_frame(ms(150), ms(0), ms(100)), Decision::Wait { sleep: ms(1), next_due: ms(150) });
        assert_eq!(after_frame(ms(3100), ms(0), ms(100)), Decision::Wait { sleep: ms(1), next_due: ms(3100) });
        assert_eq!(after_frame(ms(3101), ms(0), ms(100)), Decision::Reconnect);
    }
}
