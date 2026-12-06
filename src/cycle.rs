//! Bounded `CYCLE` detection for deterministic Game of Life states.
//!
//! `no-change` (period 1) is handled separately by `changed == false`.
//! Here we detect `period >= 2` up to [`MAX_CYCLE_PERIOD`]. Cycles with `period > MAX_CYCLE_PERIOD`
//! exist but are not reported by this bounded detector.

use std::collections::VecDeque;

pub const MAX_CYCLE_PERIOD: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stagnation {
    None,
    /// `S_{n+1} == S_n`. Kept for callers; `GameOfLife::next_generation` already exposes `changed`.
    NoChange,
    /// `S_{n+period} == S_n`, minimal `period` in `2..=MAX_CYCLE_PERIOD`.
    Cycle {
        period: usize,
    },
}

#[derive(Debug, Clone)]
pub struct CycleDetector {
    /// Previous states (not including current), bounded to `max_period`.
    history: VecDeque<Vec<bool>>,
    max_period: usize,
}

impl Default for CycleDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl CycleDetector {
    #[must_use]
    pub fn new() -> Self {
        Self::with_max_period(MAX_CYCLE_PERIOD)
    }

    #[must_use]
    pub fn with_max_period(max_period: usize) -> Self {
        Self {
            history: VecDeque::new(),
            max_period: max_period.max(1),
        }
    }

    pub fn reset(&mut self) {
        self.history.clear();
    }

    pub fn seed(&mut self, current: &[bool]) {
        self.history.clear();
        self.push_current(current);
    }

    /// Observe one newly computed state.
    ///
    /// `changed` should be `next != prev` from `GameOfLife::next_generation`.
    /// If `!changed`, returns [`Stagnation::NoChange`]. For `changed`, detects minimal `period >= 2`
    /// up to `max_period`, then records `current`.
    pub fn observe(&mut self, current: &[bool], changed: bool) -> Stagnation {
        if !changed {
            return Stagnation::NoChange;
        }

        let result = self.detect_cycle(current);
        self.push_current(current);
        result
    }

    fn detect_cycle(&self, current: &[bool]) -> Stagnation {
        for period in 2..=self.max_period {
            if self.history.len() >= period {
                let idx = self.history.len() - period;
                if self.history[idx] == current {
                    return Stagnation::Cycle { period };
                }
            }
        }
        Stagnation::None
    }

    fn push_current(&mut self, current: &[bool]) {
        self.history.push_back(current.to_vec());
        while self.history.len() > self.max_period {
            self.history.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(bits: &[u8]) -> Vec<bool> {
        bits.iter().map(|&b| b != 0).collect()
    }

    fn num(n: usize) -> Vec<bool> {
        // unique 8-bit state, no nonzero collapsing
        (0..8).map(|bit| (n & (1 << bit)) != 0).collect()
    }

    #[test]
    fn no_change_is_not_cycle_period_one() {
        let mut d = CycleDetector::new();
        d.seed(&state(&[1, 0]));
        assert_eq!(d.observe(&state(&[1, 0]), false), Stagnation::NoChange);
    }

    #[test]
    fn blinker_period_two_is_cycle() {
        // blinker vertical <-> horizontal, represented synthetically on one row for simplicity
        let mut d = CycleDetector::new();
        let a = state(&[1, 1, 1]);
        let b = state(&[0, 1, 0]);
        d.seed(&a);
        assert_eq!(d.observe(&b, true), Stagnation::None); // S1
        assert_eq!(d.observe(&a, true), Stagnation::Cycle { period: 2 });
    }

    #[test]
    fn periods_three_four_five_detected_minimal() {
        for period in [3_usize, 4, 5] {
            let mut d = CycleDetector::new();
            let seq: Vec<Vec<bool>> = (0..period).map(num).collect();
            d.seed(&seq[0]);
            for item in seq.iter().take(period).skip(1) {
                assert_eq!(d.observe(item, true), Stagnation::None);
            }
            assert_eq!(
                d.observe(&seq[0], true),
                Stagnation::Cycle { period },
                "period {period}"
            );
        }
    }

    #[test]
    fn period_six_not_reported_when_max_is_five() {
        let mut d = CycleDetector::new(); // max 5
        let seq: Vec<Vec<bool>> = (0..6).map(num).collect();
        d.seed(&seq[0]);
        for item in seq.iter().take(5).skip(1) {
            assert_eq!(d.observe(item, true), Stagnation::None);
        }
        assert_eq!(d.observe(&seq[5], true), Stagnation::None); // not a repeat anyway
                                                                // closing the period-6 cycle must not report CYCLE p=6
        assert_eq!(d.observe(&seq[0], true), Stagnation::None);
    }

    #[test]
    fn history_is_bounded() {
        let mut d = CycleDetector::new();
        for i in 0..100_u8 {
            d.observe(&state(&[i, 0]), true);
            assert!(d.history.len() <= MAX_CYCLE_PERIOD);
        }
    }

    #[test]
    fn reset_clears_history_and_seed() {
        let mut d = CycleDetector::new();
        d.seed(&state(&[1]));
        d.observe(&state(&[0]), true);
        d.reset();
        assert!(d.history.is_empty());
        d.seed(&state(&[1]));
        assert_eq!(d.history.len(), 1);
    }

    #[test]
    fn minimal_period_wins() {
        let mut d = CycleDetector::new();
        let a = state(&[1]);
        let b = state(&[0]);
        d.seed(&a);
        assert_eq!(d.observe(&b, true), Stagnation::None);
        assert_eq!(d.observe(&a, true), Stagnation::Cycle { period: 2 });
    }
}
