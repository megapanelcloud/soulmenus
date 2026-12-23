//! Vanilla's experience points of levels.

/// Points from a level to the next.
pub fn to_next(level: i64) -> i64 {
    match level {
        ..=15 => 2 * level + 7,
        16..=30 => 5 * level - 38,
        _ => 9 * level - 158,
    }
}

/// Points from nothing to a level.
pub fn to_reach(level: i64) -> i64 {
    // The sums of `to_next`, which stay whole numbers.
    match level {
        ..=0 => 0,
        1..=16 => level * level + 6 * level,
        17..=31 => (5 * level * level - 81 * level) / 2 + 360,
        _ => (9 * level * level - 325 * level) / 2 + 2220,
    }
}

/// All points of a player with a level and the progress (0 to 1) to the next.
pub fn total(level: i64, progress: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let part = (to_next(level) as f64 * progress.clamp(0.0, 1.0)).round() as i64;
    to_reach(level) + part
}

/// The level and progress of a number of points.
pub fn level_of(points: i64) -> (i64, f64) {
    let points = points.clamp(0, i64::from(i32::MAX));
    // The highest level the points reach.
    let (mut low, mut high) = (0, 25_000);
    while low < high {
        let middle = (low + high + 1) / 2;
        if to_reach(middle) <= points {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let progress = (points - to_reach(low)) as f64 / to_next(low) as f64;
    (low, progress)
}

/// An amount of experience: points, or levels with an `L` behind the number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    Points(i64),
    Levels(i64),
}

impl Amount {
    pub fn parse(text: &str) -> Option<Amount> {
        let text = text.trim();
        let number = |t: &str| t.trim().parse::<i64>().ok().filter(|n| *n >= 0);
        match text.strip_suffix(['l', 'L']) {
            Some(levels) => number(levels).map(Amount::Levels),
            None => number(text).map(Amount::Points),
        }
    }

    /// The level and progress after giving it (`sign` 1) or taking it (`sign` -1).
    pub fn change(self, level: i64, progress: f64, sign: i64) -> (i64, f64) {
        match self {
            Amount::Points(n) => {
                level_of(total(level, progress).saturating_add(n.saturating_mul(sign)))
            }
            Amount::Levels(n) => {
                let to = level.saturating_add(n.saturating_mul(sign));
                if to < 0 {
                    (0, 0.0)
                } else {
                    (to.min(i64::from(i32::MAX)), progress)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_match_the_steps() {
        let mut sum = 0;
        for level in 0..200 {
            assert_eq!(to_reach(level), sum, "level {level}");
            sum += to_next(level);
        }
    }

    #[test]
    fn points_and_levels_convert_both_ways() {
        for points in [0, 1, 6, 7, 352, 1507, 100_000, i64::from(i32::MAX)] {
            let (level, progress) = level_of(points);
            assert!((0.0..1.0).contains(&progress), "{points}: {progress}");
            assert_eq!(total(level, progress), points);
        }
    }

    #[test]
    fn amounts_change_points_or_levels() {
        assert_eq!(Amount::parse("5L"), Some(Amount::Levels(5)));
        assert_eq!(Amount::parse(" 40 "), Some(Amount::Points(40)));
        assert_eq!(Amount::parse("-4"), None);
        assert_eq!(Amount::parse("x"), None);
        assert_eq!(Amount::Levels(3).change(10, 0.5, -1), (7, 0.5));
        assert_eq!(Amount::Levels(30).change(10, 0.5, -1), (0, 0.0));
        assert_eq!(Amount::Points(7).change(0, 0.0, 1), (1, 0.0));
        assert_eq!(Amount::Points(99).change(1, 0.0, -1), (0, 0.0));
    }
}
