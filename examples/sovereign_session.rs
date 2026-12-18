use neuro_core::control::{ControlBounds, ControlError, SessionControl};
use neuro_core::state::SessionState;

fn main() -> Result<(), ControlError> {
    let mut session = SessionControl::new(1, ControlBounds::new(2));

    session.start()?;
    session.synchronize(2, 0)?;
    session.lock()?;
    session.unlock()?;
    session.veto()?;
    session.clear_veto()?;

    assert_eq!(session.state(), SessionState::Idle);
    Ok(())
}
