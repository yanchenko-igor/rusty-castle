//! External representations and services, independent of GTK.

pub mod engine_settings;
pub mod engines;
pub mod history_store;
pub mod migration;
pub mod notation;
pub mod online_store;
pub mod pgn;
pub mod preferences;
pub mod tailcat;
pub mod tournament_store;

/// Reserved for approved server profiles and transcript parsing.
pub mod ics {}

/// Reserved for settings, files, and tournament persistence.
pub mod storage {}
