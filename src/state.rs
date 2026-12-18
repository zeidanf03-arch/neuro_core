#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionState {
    Idle,
    Active,
    Locked,
    Vetoed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidTransition {
    pub from: SessionState,
    pub to: SessionState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SessionStateMachine {
    state: SessionState,
}

impl SessionStateMachine {
    pub const fn new() -> Self {
        Self {
            state: SessionState::Idle,
        }
    }

    pub const fn state(&self) -> SessionState {
        self.state
    }

    pub const fn can_transition_to(&self, next: SessionState) -> bool {
        matches!(
            (self.state, next),
            (SessionState::Idle, SessionState::Active)
                | (SessionState::Active, SessionState::Idle)
                | (SessionState::Active, SessionState::Locked)
                | (SessionState::Active, SessionState::Vetoed)
                | (SessionState::Locked, SessionState::Active)
                | (SessionState::Locked, SessionState::Idle)
                | (SessionState::Vetoed, SessionState::Idle)
        )
    }

    pub fn transition_to(&mut self, next: SessionState) -> Result<(), InvalidTransition> {
        if !self.can_transition_to(next) {
            return Err(InvalidTransition {
                from: self.state,
                to: next,
            });
        }

        self.state = next;
        Ok(())
    }
}

impl Default for SessionStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{InvalidTransition, SessionState, SessionStateMachine};

    const STATES: [SessionState; 4] = [
        SessionState::Idle,
        SessionState::Active,
        SessionState::Locked,
        SessionState::Vetoed,
    ];

    #[test]
    fn starts_idle_and_default_matches_new() {
        assert_eq!(SessionStateMachine::new().state(), SessionState::Idle);
        assert_eq!(
            SessionStateMachine::default(),
            SessionStateMachine::new()
        );
    }

    #[test]
    fn accepts_only_the_explicitly_allowed_transitions() {
        let allowed = [
            (SessionState::Idle, SessionState::Active),
            (SessionState::Active, SessionState::Idle),
            (SessionState::Active, SessionState::Locked),
            (SessionState::Active, SessionState::Vetoed),
            (SessionState::Locked, SessionState::Active),
            (SessionState::Locked, SessionState::Idle),
            (SessionState::Vetoed, SessionState::Idle),
        ];

        for from in STATES {
            for to in STATES {
                let expected = allowed.contains(&(from, to));
                let mut machine = SessionStateMachine { state: from };

                assert_eq!(
                    machine.transition_to(to).is_ok(),
                    expected,
                    "unexpected transition from {from:?} to {to:?}"
                );
                assert_eq!(machine.state(), if expected { to } else { from });
            }
        }
    }

    #[test]
    fn rejected_transition_reports_source_and_destination() {
        let mut machine = SessionStateMachine::new();

        assert_eq!(
            machine.transition_to(SessionState::Vetoed),
            Err(InvalidTransition {
                from: SessionState::Idle,
                to: SessionState::Vetoed,
            })
        );
        assert_eq!(machine.state(), SessionState::Idle);
    }
}