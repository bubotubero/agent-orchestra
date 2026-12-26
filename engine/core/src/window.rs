//! Proportional Sliding-Window Accumulator & Priority Staggerer (ADR-003 & Spec 02).

use orchestra_protocol::SignalType;
use std::collections::{BTreeMap, VecDeque};

/// Logarithmic proportional magnitude `M(x) = clamp(log2(1 + x) / log2(1 + x_ref), 0, 1)`.
pub fn proportional_magnitude(x: u32, x_ref: u32) -> f32 {
    let num = (1.0 + x.max(1) as f32).log2();
    let den = (1.0 + x_ref.max(1) as f32).log2();
    (num / den).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccumulatedEvent {
    pub signal_type: SignalType,
    pub count: u32,
    pub pan: f32,
    pub priority_rank: u8,
    pub scope_idle: bool,
    pub scope_id: String,
}

/// Accumulates foreground key events during a window `W` and flushes strictly
/// ONE highest-salience winner on the Heartbeat `Lub` downbeat, staggering any
/// secondary competing categories cleanly to `+1 beat`.
#[derive(Debug, Default, Clone)]
pub struct WindowAccumulator {
    pending: BTreeMap<SignalType, AccumulatedEvent>,
    deferred: VecDeque<AccumulatedEvent>,
}

impl WindowAccumulator {
    pub fn push(
        &mut self,
        signal_type: SignalType,
        count: u32,
        pan: f32,
        priority_rank: u8,
        scope_idle: bool,
        scope_id: String,
    ) {
        let entry = self
            .pending
            .entry(signal_type.clone())
            .or_insert_with(|| AccumulatedEvent {
                signal_type,
                count: 0,
                pan,
                priority_rank,
                scope_idle: false,
                scope_id: scope_id.clone(),
            });
        entry.count = entry.count.saturating_add(count.max(1));
        entry.pan = pan;
        entry.priority_rank = entry.priority_rank.min(priority_rank);
        entry.scope_idle |= scope_idle;
        entry.scope_id = scope_id;
    }

    /// Flushes the highest-salience category for the current `Lub` downbeat and
    /// defers any secondary competing categories to subsequent beats.
    pub fn flush_on_lub(&mut self) -> Option<AccumulatedEvent> {
        if !self.pending.is_empty() {
            let mut items: Vec<AccumulatedEvent> =
                std::mem::take(&mut self.pending).into_values().collect();
            // Deterministic sort: lowest priority_rank first, tie-break by SignalType enum order
            items.sort_by(|a, b| {
                a.priority_rank
                    .cmp(&b.priority_rank)
                    .then_with(|| a.signal_type.cmp(&b.signal_type))
            });
            let mut iter = items.into_iter();
            let winner = iter.next();
            for secondary in iter {
                self.deferred.push_back(secondary);
            }
            return winner;
        }
        self.deferred.pop_front()
    }

    pub fn has_pending_or_deferred(&self) -> bool {
        !self.pending.is_empty() || !self.deferred.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proportional_magnitude_matches_spec_02() {
        let m1 = proportional_magnitude(1, 9);
        let m3 = proportional_magnitude(3, 9);
        let m9 = proportional_magnitude(9, 9);
        assert!((m1 - 0.301).abs() < 0.01);
        assert!((m3 - 0.602).abs() < 0.01);
        assert!((m9 - 1.000).abs() < 0.001);
        assert!(m1 < m3 && m3 < m9);
    }

    #[test]
    fn competing_signals_stagger_cleanly() {
        let mut acc = WindowAccumulator::default();
        acc.push(SignalType::AgentCompleted, 4, -0.4, 4, false, "s".into());
        acc.push(SignalType::AgentKilled, 5, 0.4, 1, false, "s".into());

        let beat1 = acc.flush_on_lub().unwrap();
        assert_eq!(beat1.signal_type, SignalType::AgentKilled);
        assert_eq!(beat1.count, 5);

        let beat2 = acc.flush_on_lub().unwrap();
        assert_eq!(beat2.signal_type, SignalType::AgentCompleted);
        assert_eq!(beat2.count, 4);

        assert!(acc.flush_on_lub().is_none());
    }
}
