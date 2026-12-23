//! `<chance=…>` of an action.

pub(crate) fn lucky(chance: &str) -> bool {
    match chance.trim().trim_end_matches('%').parse::<f64>() {
        Ok(chance) => random_percent() < chance,
        // A chance that is no number is none.
        Err(_) => false,
    }
}

/// A random number from 0 to 100, without 100.
fn random_percent() -> f64 {
    use std::hash::{BuildHasher, Hasher};
    // Every `RandomState` has new random keys, which is random enough for chances.
    let hash = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    f64::from(u32::try_from(hash >> 32).unwrap_or(0)) / (f64::from(u32::MAX) + 1.0) * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chances() {
        assert!((0..1000).all(|_| lucky("100") && !lucky("0") && !lucky("x")));
        let hits = (0..4000).filter(|_| lucky("50%")).count();
        assert!((1700..2300).contains(&hits), "{hits}");
    }
}
