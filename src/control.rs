use crate::state::{InvalidTransition, SessionState, SessionStateMachine};
use crate::meta::{AdaptationMode, EvolutionAction, MetaGovernor, SessionTelemetry};
use crate::sync::{EpochTracker, SyncError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ControlBounds {
    min_epoch_drift: u64,
    initial_epoch_drift: u64,
    max_epoch_drift: u64,
}

impl ControlBounds {
    pub const fn new(max_epoch_drift: u64) -> Self {
        Self {
            min_epoch_drift: 0,
            initial_epoch_drift: max_epoch_drift,
            max_epoch_drift,
        }
    }

    pub const fn with_drift_limits(
        min_epoch_drift: u64,
        initial_epoch_drift: u64,
        max_epoch_drift: u64,
    ) -> Result<Self, InvalidDriftBounds> {
        if min_epoch_drift <= initial_epoch_drift && initial_epoch_drift <= max_epoch_drift {
            Ok(Self {
                min_epoch_drift,
                initial_epoch_drift,
                max_epoch_drift,
            })
        } else {
            Err(InvalidDriftBounds {
                min_epoch_drift,
                initial_epoch_drift,
                max_epoch_drift,
            })
        }
    }

    pub const fn min_epoch_drift(&self) -> u64 {
        self.min_epoch_drift
    }

    pub const fn initial_epoch_drift(&self) -> u64 {
        self.initial_epoch_drift
    }

    pub const fn max_epoch_drift(&self) -> u64 {
        self.max_epoch_drift
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidDriftBounds {
    pub min_epoch_drift: u64,
    pub initial_epoch_drift: u64,
    pub max_epoch_drift: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ControlError {
    InvalidTransition(InvalidTransition),
    Synchronization(SyncError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SessionControl {
    state: SessionStateMachine,
    epoch: EpochTracker,
    bounds: ControlBounds,
    governor: MetaGovernor,
    last_evolution_action: Option<EvolutionAction>,
}

impl SessionControl {
    pub const fn new(initial_epoch: u64, bounds: ControlBounds) -> Self {
        Self::new_with_mode(initial_epoch, bounds, AdaptationMode::BoundedAutoTune)
    }

    pub const fn new_with_mode(
        initial_epoch: u64,
        bounds: ControlBounds,
        mode: AdaptationMode,
    ) -> Self {
        Self {
            state: SessionStateMachine::new(),
            epoch: EpochTracker::new(initial_epoch, bounds.max_epoch_drift),
            bounds,
            governor: MetaGovernor::new(
                mode,
                bounds.initial_epoch_drift,
                bounds.min_epoch_drift,
                bounds.max_epoch_drift,
            ),
            last_evolution_action: None,
        }
    }

    pub const fn state(&self) -> SessionState {
        self.state.state()
    }

    pub const fn epoch_tracker(&self) -> &EpochTracker {
        &self.epoch
    }

    pub const fn bounds(&self) -> ControlBounds {
        self.bounds
    }

    pub const fn current_drift_limit(&self) -> u64 {
        self.governor.current_drift_limit()
    }

    pub const fn telemetry(&self) -> &SessionTelemetry {
        self.governor.telemetry()
    }

    pub const fn last_evolution_action(&self) -> Option<EvolutionAction> {
        self.last_evolution_action
    }

    pub fn start(&mut self) -> Result<(), ControlError> {
        self.transition_from(SessionState::Idle, SessionState::Active)
    }

    pub fn stop(&mut self) -> Result<(), ControlError> {
        self.transition_to(SessionState::Idle)
    }

    pub fn lock(&mut self) -> Result<(), ControlError> {
        self.transition_from(SessionState::Active, SessionState::Locked)
    }

    pub fn unlock(&mut self) -> Result<(), ControlError> {
        self.transition_from(SessionState::Locked, SessionState::Active)
    }

    pub fn veto(&mut self) -> Result<(), ControlError> {
        self.transition_from(SessionState::Active, SessionState::Vetoed)?;
        self.governor.record_veto();
        self.evaluate_meta();
        Ok(())
    }

    pub fn clear_veto(&mut self) -> Result<(), ControlError> {
        self.transition_from(SessionState::Vetoed, SessionState::Idle)
    }

    pub fn synchronize(
        &mut self,
        incoming_epoch: u64,
        incoming_sequence: u64,
    ) -> Result<(), ControlError> {
        let current_epoch = self.epoch.epoch();
        let active_limit = self.current_drift_limit();
        let result = if incoming_epoch > current_epoch
            && incoming_epoch - current_epoch > active_limit
        {
            Err(SyncError::EpochDriftExceeded {
                current: current_epoch,
                incoming: incoming_epoch,
                max_drift: active_limit,
            })
        } else {
            self.epoch.synchronize(incoming_epoch, incoming_sequence)
        };

        match result {
            Ok(()) => {
                self.governor.record_sync_ok();
                self.evaluate_meta();
                Ok(())
            }
            Err(error) => {
                self.governor.record_sync_rejected();
                self.evaluate_meta();
                Err(ControlError::Synchronization(error))
            }
        }
    }

    fn transition_to(&mut self, next: SessionState) -> Result<(), ControlError> {
        match self.state.transition_to(next) {
            Ok(()) => Ok(()),
            Err(error) => {
                self.record_invalid_transition();
                Err(ControlError::InvalidTransition(error))
            }
        }
    }

    fn transition_from(
        &mut self,
        expected: SessionState,
        next: SessionState,
    ) -> Result<(), ControlError> {
        if self.state() != expected {
            self.record_invalid_transition();
            return Err(ControlError::InvalidTransition(InvalidTransition {
                from: self.state(),
                to: next,
            }));
        }

        self.transition_to(next)
    }

    fn record_invalid_transition(&mut self) {
        self.governor.record_invalid_transition();
        self.evaluate_meta();
    }

    fn evaluate_meta(&mut self) {
        let action = self.governor.evaluate_and_evolve();
        self.last_evolution_action = Some(action);
    }
}

#[cfg(test)]
mod tests {
    use super::{ControlBounds, ControlError, SessionControl};
    use crate::state::{InvalidTransition, SessionState};
    use crate::sync::SyncError;

    fn control() -> SessionControl {
        SessionControl::new(10, ControlBounds::new(2))
    }

    #[test]
    fn controls_follow_the_session_state_machine() {
        let mut control = control();

        assert_eq!(control.state(), SessionState::Idle);
        control.start().unwrap();
        control.lock().unwrap();
        assert_eq!(control.state(), SessionState::Locked);
        control.unlock().unwrap();
        assert_eq!(control.state(), SessionState::Active);
        control.stop().unwrap();
        assert_eq!(control.state(), SessionState::Idle);
    }

    #[test]
    fn veto_requires_active_state_and_can_only_be_cleared_to_idle() {
        let mut control = control();

        assert_eq!(
            control.veto(),
            Err(ControlError::InvalidTransition(InvalidTransition {
                from: SessionState::Idle,
                to: SessionState::Vetoed,
            }))
        );

        control.start().unwrap();
        control.veto().unwrap();
        assert_eq!(control.state(), SessionState::Vetoed);
        assert_eq!(
            control.start(),
            Err(ControlError::InvalidTransition(InvalidTransition {
                from: SessionState::Vetoed,
                to: SessionState::Active,
            }))
        );
        control.clear_veto().unwrap();
        assert_eq!(control.state(), SessionState::Idle);
    }

    #[test]
    fn synchronization_obeys_configured_epoch_drift_bound() {
        let mut control = control();

        control.synchronize(12, 0).unwrap();
        assert_eq!(control.epoch_tracker().epoch(), 12);
        assert_eq!(control.epoch_tracker().last_sequence(), Some(0));
        assert_eq!(
            control.synchronize(15, 1),
            Err(ControlError::Synchronization(
                SyncError::EpochDriftExceeded {
                    current: 12,
                    incoming: 15,
                    max_drift: 2,
                }
            ))
        );
        assert_eq!(control.epoch_tracker().epoch(), 12);
        assert_eq!(control.bounds().max_epoch_drift(), 2);
    }

    #[test]
    fn lock_and_unlock_reject_invalid_source_states() {
        let mut control = control();

        assert!(matches!(
            control.unlock(),
            Err(ControlError::InvalidTransition(_))
        ));
        control.start().unwrap();
        control.lock().unwrap();
        assert!(matches!(
            control.lock(),
            Err(ControlError::InvalidTransition(_))
        ));
    }

    #[test]
    fn rejects_invalid_drift_bounds() {
        assert_eq!(
            ControlBounds::with_drift_limits(4, 3, 5),
            Err(super::InvalidDriftBounds {
                min_epoch_drift: 4,
                initial_epoch_drift: 3,
                max_epoch_drift: 5,
            })
        );
    }
}