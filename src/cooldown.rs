//! Cooldowns per player (`[ephemeralcooldown] <id> <duration>`), kept over server restarts in
//! a small file.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::state::lock;

/// Ended cooldowns are dropped when this many entries were added since the last time.
const SWEEP_EVERY: usize = 1024;

#[derive(Debug, Default)]
struct Entries {
    ends: HashMap<(u128, String), u64>,
    added: usize,
}

#[derive(Debug, Default)]
pub struct Cooldowns(Mutex<Entries>);

/// Milliseconds since 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl Cooldowns {
    /// Starts a cooldown; a duration of 0 ends it.
    pub fn set(&self, player: u128, id: &str, millis: u64, now: u64) {
        let mut entries = lock(&self.0);
        let key = (player, id.to_owned());
        if millis == 0 {
            entries.ends.remove(&key);
            return;
        }
        entries.ends.insert(key, now.saturating_add(millis));
        entries.added += 1;
        if entries.added >= SWEEP_EVERY {
            entries.added = 0;
            entries.ends.retain(|_, end| *end > now);
        }
    }

    /// Milliseconds left, 0 when it is over or never started.
    pub fn remaining(&self, player: u128, id: &str, now: u64) -> u64 {
        lock(&self.0)
            .ends
            .get(&(player, id.to_owned()))
            .map_or(0, |end| end.saturating_sub(now))
    }

    /// The running cooldowns, one per line: `<player> <end> <id>`.
    pub fn save(&self, now: u64) -> String {
        let entries = lock(&self.0);
        let mut lines: Vec<String> = entries
            .ends
            .iter()
            .filter(|(_, end)| **end > now)
            .map(|((player, id), end)| format!("{player:032x} {end} {id}\n"))
            .collect();
        lines.sort_unstable();
        lines.concat()
    }

    /// Takes over what [`save`](Self::save) wrote; broken lines are skipped.
    pub fn load(&self, text: &str, now: u64) {
        let mut entries = lock(&self.0);
        for line in text.lines() {
            let mut parts = line.splitn(3, ' ');
            let (Some(player), Some(end), Some(id)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if let (Ok(player), Ok(end)) = (u128::from_str_radix(player, 16), end.parse())
                && end > now
            {
                entries.ends.insert((player, id.to_owned()), end);
            }
        }
    }
}

/// A duration in milliseconds: seconds (`30`, `0.25`) or with `s`, `m`, `h` or `d` (`5m`).
pub fn parse_duration(text: &str) -> Option<u64> {
    let text = text.trim().to_ascii_lowercase();
    let (number, factor) = match text.char_indices().last()? {
        (at, 's') => (text.get(..at)?, 1.0),
        (at, 'm') => (text.get(..at)?, 60.0),
        (at, 'h') => (text.get(..at)?, 3600.0),
        (at, 'd') => (text.get(..at)?, 86400.0),
        _ => (text.as_str(), 1.0),
    };
    let seconds = number.trim().parse::<f64>().ok()? * factor;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    (seconds.is_finite() && seconds >= 0.0).then_some((seconds * 1000.0) as u64)
}

/// Seconds, rounded up: a running cooldown never shows as 0.
pub fn seconds(millis: u64) -> u64 {
    millis.div_ceil(1000)
}

/// `1h 2m 3s` without the units that are zero; empty for nothing.
pub fn format(millis: u64) -> String {
    let all = seconds(millis);
    let parts = [
        (all / 86400, 'd'),
        (all / 3600 % 24, 'h'),
        (all / 60 % 60, 'm'),
        (all % 60, 's'),
    ];
    let shown: Vec<String> = parts
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| format!("{n}{unit}"))
        .collect();
    shown.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_and_end() {
        let c = Cooldowns::default();
        c.set(1, "daily", 5_000, 1_000);
        assert_eq!(c.remaining(1, "daily", 2_000), 4_000);
        assert_eq!(c.remaining(1, "daily", 9_000), 0);
        assert_eq!(c.remaining(2, "daily", 2_000), 0);
        c.set(1, "daily", 0, 2_000);
        assert_eq!(c.remaining(1, "daily", 2_000), 0);
    }

    #[test]
    fn survive_a_restart() {
        let c = Cooldowns::default();
        c.set(u128::MAX, "with space", 5_000, 1_000);
        c.set(7, "over", 10, 1_000);
        let saved = c.save(2_000);
        let again = Cooldowns::default();
        again.load(&format!("{saved}broken\nx y z\n"), 2_000);
        assert_eq!(again.remaining(u128::MAX, "with space", 2_000), 4_000);
        assert_eq!(again.save(2_000), saved);
    }

    #[test]
    fn ended_ones_are_dropped() {
        let c = Cooldowns::default();
        for i in 0..2_000_u64 {
            c.set(u128::from(i), "x", 1, i * 10);
        }
        assert!(lock(&c.0).ends.len() < SWEEP_EVERY * 2);
        assert!(lock(&c.0).ends.len() <= 2_000 - SWEEP_EVERY + 1);
    }

    #[test]
    fn durations_read_and_show() {
        assert_eq!(parse_duration("30"), Some(30_000));
        assert_eq!(parse_duration("0.25s"), Some(250));
        assert_eq!(parse_duration("5m"), Some(300_000));
        assert_eq!(parse_duration("1D"), Some(86_400_000));
        for bad in ["", "m", "-5", "nan", "inf", "5x"] {
            assert_eq!(parse_duration(bad), None, "{bad}");
        }
        assert_eq!(format(3_723_000), "1h 2m 3s");
        assert_eq!(format(1), "1s");
        assert_eq!(format(0), "");
    }
}
