#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncError {
    StaleEpoch {
        current: u64,
        incoming: u64,
    },
    EpochDriftExceeded {
        current: u64,
        incoming: u64,
        max_drift: u64,
    },
    StaleSequence {
        current: u64,
        incoming: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Synchronizer {
    epoch: u64,
    last_sequence: Option<u64>,
    max_epoch_drift: u64,
}

pub type EpochTracker = Synchronizer;

impl Synchronizer {
    pub const fn new(initial_epoch: u64, max_epoch_drift: u64) -> Self {
        Self {
            epoch: initial_epoch,
            last_sequence: None,
            max_epoch_drift,
        }
    }

    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    pub const fn last_sequence(&self) -> Option<u64> {
        self.last_sequence
    }

    pub const fn max_epoch_drift(&self) -> u64 {
        self.max_epoch_drift
    }

    pub fn synchronize(
        &mut self,
        incoming_epoch: u64,
        incoming_sequence: u64,
    ) -> Result<(), SyncError> {
        if incoming_epoch < self.epoch {
            return Err(SyncError::StaleEpoch {
                current: self.epoch,
                incoming: incoming_epoch,
            });
        }

        let drift = incoming_epoch - self.epoch;
        if drift > self.max_epoch_drift {
            return Err(SyncError::EpochDriftExceeded {
                current: self.epoch,
                incoming: incoming_epoch,
                max_drift: self.max_epoch_drift,
            });
        }

        if incoming_epoch == self.epoch {
            if let Some(current_sequence) = self.last_sequence {
                if incoming_sequence <= current_sequence {
                    return Err(SyncError::StaleSequence {
                        current: current_sequence,
                        incoming: incoming_sequence,
                    });
                }
            }
        } else {
            self.epoch = incoming_epoch;
            self.last_sequence = None;
        }

        self.last_sequence = Some(incoming_sequence);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{SyncError, Synchronizer};

    #[test]
    fn accepts_monotonic_sequences_in_the_current_epoch() {
        let mut sync = Synchronizer::new(4, 2);

        assert_eq!(sync.synchronize(4, 0), Ok(()));
        assert_eq!(sync.synchronize(4, 1), Ok(()));
        assert_eq!(sync.epoch(), 4);
        assert_eq!(sync.last_sequence(), Some(1));
    }

    #[test]
    fn rejects_stale_epochs_and_sequences_without_mutating_state() {
        let mut sync = Synchronizer::new(4, 2);
        sync.synchronize(4, 7).unwrap();

        assert_eq!(
            sync.synchronize(3, 8),
            Err(SyncError::StaleEpoch {
                current: 4,
                incoming: 3,
            })
        );
        assert_eq!(
            sync.synchronize(4, 7),
            Err(SyncError::StaleSequence {
                current: 7,
                incoming: 7,
            })
        );
        assert_eq!(sync.epoch(), 4);
        assert_eq!(sync.last_sequence(), Some(7));
    }

    #[test]
    fn accepts_epoch_drift_at_the_limit_and_resets_the_sequence() {
        let mut sync = Synchronizer::new(4, 2);
        sync.synchronize(4, 100).unwrap();

        assert_eq!(sync.synchronize(6, 0), Ok(()));
        assert_eq!(sync.epoch(), 6);
        assert_eq!(sync.last_sequence(), Some(0));
        assert_eq!(sync.synchronize(6, 1), Ok(()));
    }

    #[test]
    fn rejects_excessive_epoch_drift_without_mutating_state() {
        let mut sync = Synchronizer::new(4, 2);
        sync.synchronize(4, 9).unwrap();

        assert_eq!(
            sync.synchronize(7, 0),
            Err(SyncError::EpochDriftExceeded {
                current: 4,
                incoming: 7,
                max_drift: 2,
            })
        );
        assert_eq!(sync.epoch(), 4);
        assert_eq!(sync.last_sequence(), Some(9));
    }
}