use crate::state::{InvalidTransition, SessionState, SessionStateMachine};
use crate::sync::{EpochTracker, SyncError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ControlBounds {
    max_epoch_drift: u64,
}

impl ControlBounds {
    pub const fn new(max_epoch_drift: u64) -> Self {
        Self { max_epoch_drift }
    }

    pub const fn max_epoch_drift(&self) -> u64 {
        self.max_epoch_drift
    }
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
}

impl SessionControl {
    pub const fn new(initial_epoch: u64, bounds: ControlBounds) -> Self {
        Self {
            state: SessionStateMachine::new(),
            epoch: EpochTracker::new(initial_epoch, bounds.max_epoch_drift),
            bounds,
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
        self.transition_from(SessionState::Active, SessionState::Vetoed)
    }

    pub fn clear_veto(&mut self) -> Result<(), ControlError> {
        self.transition_from(SessionState::Vetoed, SessionState::Idle)
    }

    pub fn synchronize(
        &mut self,
        incoming_epoch: u64,
        incoming_sequence: u64,
    ) -> Result<(), ControlError> {
        self.epoch
            .synchronize(incoming_epoch, incoming_sequence)
            .map_err(ControlError::Synchronization)
    }

    fn transition_to(&mut self, next: SessionState) -> Result<(), ControlError> {
        self.state
            .transition_to(next)
            .map_err(ControlError::InvalidTransition)
    }

    fn transition_from(
        &mut self,
        expected: SessionState,
        next: SessionState,
    ) -> Result<(), ControlError> {
        if self.state() != expected {
            return Err(ControlError::InvalidTransition(InvalidTransition {
                from: self.state(),
                to: next,
            }));
        }

        self.transition_to(next)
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
}