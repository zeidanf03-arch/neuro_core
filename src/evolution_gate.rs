//! بوابة التطور الدائم (Continuous Evolution Gate) لنواة neuro_core.
//! تضبط دورات التكيّف بحدود زمنية ورقمية في بيئة no_std.

use crate::meta::{AdaptationMode, EvolutionAction, MetaGovernor, SessionTelemetry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateStatus {
    Applied(EvolutionAction),
    CoolingDown { remaining_ticks: u32 },
    BudgetExhausted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvolutionReport {
    pub tick: u64,
    pub previous_limit: u64,
    pub current_limit: u64,
    pub stability_score: u8,
    pub status: GateStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContinuousEvolutionGate {
    governor: MetaGovernor,
    tick: u64,
    cooldown_ticks: u32,
    ticks_since_last_change: u32,
    max_changes_per_window: u32,
    changes_in_window: u32,
    window_size: u32,
    window_elapsed: u32,
    auto_reset_on_recommendation: bool,
}

pub struct GovernorRecorder<'a> {
    governor: &'a mut MetaGovernor,
}

impl GovernorRecorder<'_> {
    pub fn record_sync_ok(&mut self) {
        self.governor.record_sync_ok();
    }

    pub fn record_sync_rejected(&mut self) {
        self.governor.record_sync_rejected();
    }

    pub fn record_invalid_transition(&mut self) {
        self.governor.record_invalid_transition();
    }

    pub fn record_veto(&mut self) {
        self.governor.record_veto();
    }
}

impl ContinuousEvolutionGate {
    pub const fn new(
        governor: MetaGovernor,
        cooldown_ticks: u32,
        max_changes_per_window: u32,
        window_size: u32,
        auto_reset_on_recommendation: bool,
    ) -> Self {
        Self {
            governor,
            tick: 0,
            cooldown_ticks,
            ticks_since_last_change: cooldown_ticks,
            max_changes_per_window,
            changes_in_window: 0,
            window_size: if window_size == 0 { 1 } else { window_size },
            window_elapsed: 0,
            auto_reset_on_recommendation,
        }
    }

    pub const fn governor(&self) -> &MetaGovernor {
        &self.governor
    }

    pub fn governor_mut(&mut self) -> GovernorRecorder<'_> {
        GovernorRecorder {
            governor: &mut self.governor,
        }
    }

    pub const fn telemetry(&self) -> &SessionTelemetry {
        self.governor.telemetry()
    }

    pub fn request_evolution_tick(&mut self) -> EvolutionReport {
        self.tick = self.tick.saturating_add(1);

        if self.window_elapsed >= self.window_size {
            self.window_elapsed = 0;
            self.changes_in_window = 0;
        }
        self.window_elapsed = self.window_elapsed.saturating_add(1);

        let previous_limit = self.governor.current_drift_limit();
        let stability_score = self.governor.telemetry().stability_score();

        if self.ticks_since_last_change < self.cooldown_ticks {
            let remaining = self.cooldown_ticks - self.ticks_since_last_change;
            self.ticks_since_last_change = self.ticks_since_last_change.saturating_add(1);
            return EvolutionReport {
                tick: self.tick,
                previous_limit,
                current_limit: self.governor.current_drift_limit(),
                stability_score,
                status: GateStatus::CoolingDown {
                    remaining_ticks: remaining,
                },
            };
        }

        if self.changes_in_window >= self.max_changes_per_window {
            return EvolutionReport {
                tick: self.tick,
                previous_limit,
                current_limit: self.governor.current_drift_limit(),
                stability_score,
                status: GateStatus::BudgetExhausted,
            };
        }

        let action = self.governor.evaluate_and_evolve();
        let current_limit = self.governor.current_drift_limit();
        let changed =
            current_limit != previous_limit || matches!(action, EvolutionAction::RecommendReset);

        if changed {
            self.ticks_since_last_change = 0;
            self.changes_in_window = self.changes_in_window.saturating_add(1);
        } else {
            self.ticks_since_last_change = self.ticks_since_last_change.saturating_add(1);
        }

        if matches!(action, EvolutionAction::RecommendReset) && self.auto_reset_on_recommendation {
            self.governor.reset_telemetry();
        }

        EvolutionReport {
            tick: self.tick,
            previous_limit,
            current_limit: self.governor.current_drift_limit(),
            stability_score,
            status: GateStatus::Applied(action),
        }
    }

    pub fn observe_sync_and_evolve(&mut self, accepted: bool) -> EvolutionReport {
        if accepted {
            self.governor.record_sync_ok();
        } else {
            self.governor.record_sync_rejected();
        }
        self.request_evolution_tick()
    }

    pub fn observe_veto_and_evolve(&mut self) -> EvolutionReport {
        self.governor.record_veto();
        self.request_evolution_tick()
    }

    pub fn observe_invalid_transition_and_evolve(&mut self) -> EvolutionReport {
        self.governor.record_invalid_transition();
        self.request_evolution_tick()
    }

    pub const fn mode(&self) -> AdaptationMode {
        self.governor.mode()
    }
}

#[cfg(test)]
mod tests {
    use super::{ContinuousEvolutionGate, GateStatus};
    use crate::meta::{AdaptationMode, EvolutionAction, MetaGovernor, SessionTelemetry};

    #[test]
    fn enforces_cooldown_after_change() {
        let governor = MetaGovernor::new(AdaptationMode::BoundedAutoTune, 5, 2, 10);
        let mut gate = ContinuousEvolutionGate::new(governor, 2, 5, 20, false);

        gate.governor_mut().record_sync_ok();
        gate.governor_mut().record_sync_rejected();
        let first = gate.request_evolution_tick();
        assert_eq!(first.current_limit, 4);
        assert!(matches!(first.status, GateStatus::Applied(_)));

        let second = gate.request_evolution_tick();
        assert!(matches!(
            second.status,
            GateStatus::CoolingDown { remaining_ticks: 2 }
        ));
    }

    #[test]
    fn respects_window_change_budget() {
        let governor = MetaGovernor::new(AdaptationMode::BoundedAutoTune, 5, 2, 10);
        let mut gate = ContinuousEvolutionGate::new(governor, 0, 1, 10, false);

        gate.governor_mut().record_sync_ok();
        gate.governor_mut().record_sync_ok();
        gate.governor_mut().record_sync_rejected();
        let first = gate.request_evolution_tick();
        assert_eq!(
            first.status,
            GateStatus::Applied(EvolutionAction::TightenDriftLimit { new_limit: 4 })
        );

        gate.governor_mut().record_sync_rejected();
        let second = gate.request_evolution_tick();
        assert_eq!(second.status, GateStatus::BudgetExhausted);
    }

    #[test]
    fn reports_the_actual_governor_mode() {
        let governor = MetaGovernor::new(AdaptationMode::ObserveOnly, 5, 2, 10);
        let mut gate = ContinuousEvolutionGate::new(governor, 0, 5, 10, false);

        assert_eq!(gate.mode(), AdaptationMode::ObserveOnly);
        gate.governor_mut().record_sync_ok();
        gate.governor_mut().record_sync_ok();
        let report = gate.observe_sync_and_evolve(false);
        assert_eq!(
            report.status,
            GateStatus::Applied(EvolutionAction::TightenDriftLimit { new_limit: 4 })
        );
        assert_eq!(report.current_limit, 5);
    }

    #[test]
    fn auto_reset_clears_telemetry_after_a_reset_recommendation() {
        let governor = MetaGovernor::new(AdaptationMode::ObserveOnly, 5, 2, 10);
        let mut gate = ContinuousEvolutionGate::new(governor, 0, 5, 10, true);

        let report = gate.observe_veto_and_evolve();

        assert_eq!(
            report.status,
            GateStatus::Applied(EvolutionAction::RecommendReset)
        );
        assert_eq!(gate.telemetry(), &SessionTelemetry::new());
    }
}
