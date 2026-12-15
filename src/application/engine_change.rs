//! Engine upgrade versus replacement in a tournament.
//!
//! Upgrade changes the engine for future games only. Replacement invalidates
//! the participant's earlier games and reschedules them.

use crate::{
    Error,
    application::tournament::{Pairing, Progress},
};

/// A participant's engine identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineRef {
    pub name: String,
    pub version: String,
}

/// What happened to a participant's engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Future games use the new engine; earlier results stand.
    Upgrade { participant: String, to: EngineRef },
    /// Earlier games are invalidated and rescheduled.
    Replace { participant: String, to: EngineRef },
}

/// Applies an engine change to a tournament's progress.
///
/// Returns the pairings that must be replayed (empty for an upgrade).
pub fn apply_change(
    change: &Change,
    schedule: &[Pairing],
    progress: &mut Progress,
) -> Result<Vec<Pairing>, Error> {
    match change {
        Change::Upgrade { .. } => Ok(Vec::new()),
        Change::Replace { participant, .. } => {
            let affected: Vec<Pairing> = schedule
                .iter()
                .filter(|pairing| pairing.white == *participant || pairing.black == *participant)
                .cloned()
                .collect();

            if affected.is_empty() {
                return Err(Error::InvalidInput(format!(
                    "{participant} has no scheduled games"
                )));
            }

            // Invalidate the participant's earlier games so they replay.
            progress.invalidate(&affected);
            Ok(affected)
        }
    }
}
