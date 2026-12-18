use neuro_core::control::{ControlBounds, ControlError, SessionControl};
use neuro_core::state::{InvalidTransition, SessionState};
use neuro_core::sync::SyncError;

#[test]
fn runs_a_sovereign_session_lifecycle_and_rejects_invalid_edges() {
    let mut session = SessionControl::new(7, ControlBounds::new(2));
    assert_eq!(session.state(), SessionState::Idle);

    assert_eq!(
        session.unlock(),
        Err(ControlError::InvalidTransition(InvalidTransition {
            from: SessionState::Idle,
            to: SessionState::Active,
        }))
    );
    assert_eq!(
        session.lock(),
        Err(ControlError::InvalidTransition(InvalidTransition {
            from: SessionState::Idle,
            to: SessionState::Locked,
        }))
    );
    assert_eq!(
        session.clear_veto(),
        Err(ControlError::InvalidTransition(InvalidTransition {
            from: SessionState::Idle,
            to: SessionState::Idle,
        }))
    );

    session.start().unwrap();
    assert_eq!(session.state(), SessionState::Active);
    session.synchronize(8, 0).unwrap();
    assert_eq!(session.epoch_tracker().epoch(), 8);
    assert_eq!(session.epoch_tracker().last_sequence(), Some(0));

    assert_eq!(
        session.synchronize(8, 0),
        Err(ControlError::Synchronization(SyncError::StaleSequence {
            current: 0,
            incoming: 0,
        }))
    );
    assert_eq!(
        session.synchronize(11, 1),
        Err(ControlError::Synchronization(
            SyncError::EpochDriftExceeded {
                current: 8,
                incoming: 11,
                max_drift: 2,
            }
        ))
    );
    assert_eq!(session.epoch_tracker().epoch(), 8);
    assert_eq!(session.epoch_tracker().last_sequence(), Some(0));

    session.lock().unwrap();
    assert_eq!(session.state(), SessionState::Locked);
    assert_eq!(
        session.veto(),
        Err(ControlError::InvalidTransition(InvalidTransition {
            from: SessionState::Locked,
            to: SessionState::Vetoed,
        }))
    );

    session.unlock().unwrap();
    assert_eq!(session.state(), SessionState::Active);
    session.synchronize(8, 1).unwrap();
    session.veto().unwrap();
    assert_eq!(session.state(), SessionState::Vetoed);
    assert_eq!(
        session.start(),
        Err(ControlError::InvalidTransition(InvalidTransition {
            from: SessionState::Vetoed,
            to: SessionState::Active,
        }))
    );

    session.clear_veto().unwrap();
    assert_eq!(session.state(), SessionState::Idle);
}
