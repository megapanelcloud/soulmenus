//! Which stacks an amount of items comes from.

/// For stacks given as `(slot, count)`: what stays in the slots that give, or `None` when all
/// together have less than `amount`.
pub fn take_plan(stacks: &[(u32, u32)], amount: u64) -> Option<Vec<(u32, u32)>> {
    let mut missing = amount;
    let mut plan = Vec::new();
    for &(slot, count) in stacks {
        if missing == 0 {
            break;
        }
        let taken = u32::try_from(missing).map_or(count, |m| m.min(count));
        missing -= u64::from(taken);
        plan.push((slot, count - taken));
    }
    (missing == 0).then_some(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_or_nothing() {
        let stacks = [(2, 3), (7, 64)];
        assert_eq!(take_plan(&stacks, 3), Some(vec![(2, 0)]));
        assert_eq!(take_plan(&stacks, 5), Some(vec![(2, 0), (7, 62)]));
        assert_eq!(take_plan(&stacks, 68), None);
    }
}
