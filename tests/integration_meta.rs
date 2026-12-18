use neuro_core::control::{ControlBounds, ControlError, SessionControl};
use neuro_core::meta::EvolutionAction;
use neuro_core::state::SessionState;
use neuro_core::sync::SyncError;

#[test]
fn session_control_applies_bounded_meta_decisions() {
    let bounds = ControlBounds::with_drift_limits(2, 5, 5).unwrap();
    let mut tightening = SessionControl::new(0, bounds);
    for sequence in 0..10 {
        tightening.synchronize(0, sequence).unwrap();
    }

    assert!(tightening.synchronize(6, 0).is_err());
    assert_eq!(tightening.current_drift_limit(), 4);
    assert_eq!(tightening.telemetry().accepted_syncs, 10);
    assert_eq!(tightening.telemetry().rejected_syncs, 1);
    assert_eq!(
        tightening.last_evolution_action(),
        Some(EvolutionAction::TightenDriftLimit { new_limit: 4 })
    );
    assert_eq!(
        tightening.synchronize(5, 0),
        Err(ControlError::Synchronization(
            SyncError::EpochDriftExceeded {
                current: 0,
                incoming: 5,
                max_drift: 4,
            }
        ))
    );
    assert_eq!(tightening.current_drift_limit(), 3);

    let bounds = ControlBounds::with_drift_limits(1, 3, 5).unwrap();
    let mut relaxing = SessionControl::new(2, bounds);
    for sequence in 0..10 {
        relaxing.synchronize(2, sequence).unwrap();
    }

    assert_eq!(relaxing.current_drift_limit(), 4);
    assert_eq!(
        relaxing.last_evolution_action(),
        Some(EvolutionAction::RelaxDriftLimit { new_limit: 4 })
    );

    let mut vetoing = SessionControl::new(0, ControlBounds::new(2));
    assert!(vetoing.unlock().is_err());
    assert_eq!(vetoing.telemetry().invalid_transitions, 1);

    vetoing.start().unwrap();
    vetoing.veto().unwrap();
    vetoing.clear_veto().unwrap();
    vetoing.start().unwrap();
    vetoing.veto().unwrap();

    assert_eq!(vetoing.state(), SessionState::Vetoed);
    assert_eq!(vetoing.telemetry().veto_count, 2);
    assert_eq!(
        vetoing.last_evolution_action(),
        Some(EvolutionAction::RecommendReset)
    );
}
