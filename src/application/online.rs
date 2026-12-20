//! Wire protocol for online play over a tailcat stream.
//!
//! Messages are one JSON object per line. The accepting side (host) owns the
//! authoritative game state and clocks; the challenger is the guest.

use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 2;
/// Hard limit for one incoming protocol line.
pub const MAX_LINE_BYTES: usize = 64 * 1024;
/// Maximum chat text length accepted from a peer or typed locally.
pub const MAX_CHAT_BYTES: usize = 2000;

/// The two variants supported for online play in the first version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineVariant {
    Standard,
    Chess960,
}

impl OnlineVariant {
    pub fn key(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Chess960 => "chess960",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "standard" => Some(Self::Standard),
            "chess960" => Some(Self::Chess960),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Chess960 => "Chess960",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OnlineMessage {
    Hello {
        version: u32,
        nickname: String,
        address: String,
    },
    Challenge {
        id: String,
        variant: String,
        time_control: String,
        /// The challenger's preferred colour: `white` or `black`.
        color: String,
    },
    Accept {
        id: String,
    },
    Decline {
        id: String,
        reason: Option<String>,
    },
    Start {
        id: String,
        variant: String,
        time_control: String,
        start_fen: Option<String>,
        white: String,
        black: String,
        host_is_white: bool,
    },
    MoveIntent {
        id: String,
        ply: usize,
        uci: String,
    },
    MoveApplied {
        id: String,
        ply: usize,
        uci: String,
        white_ms: u64,
        black_ms: u64,
        turn: String,
    },
    MoveRejected {
        id: String,
        reason: String,
    },
    ClockSync {
        id: String,
        white_ms: u64,
        black_ms: u64,
        turn: String,
        running: bool,
    },
    Chat {
        id: Option<String>,
        text: String,
    },
    Resign {
        id: String,
    },
    GameOver {
        id: String,
        result: String,
        reason: String,
    },
}

impl OnlineMessage {
    pub fn encode(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|error| format!("online message: {error}"))
    }

    pub fn decode(line: &str) -> Result<Self, String> {
        serde_json::from_str(line).map_err(|error| format!("online message: {error}"))
    }

    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Hello { .. } | Self::Chat { id: None, .. } => None,
            Self::Challenge { id, .. }
            | Self::Accept { id }
            | Self::Decline { id, .. }
            | Self::Start { id, .. }
            | Self::MoveIntent { id, .. }
            | Self::MoveApplied { id, .. }
            | Self::MoveRejected { id, .. }
            | Self::ClockSync { id, .. }
            | Self::Resign { id }
            | Self::GameOver { id, .. } => Some(id),
            Self::Chat { id: Some(id), .. } => Some(id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_round_trip() {
        let message = OnlineMessage::MoveApplied {
            id: "game-1".to_owned(),
            ply: 2,
            uci: "e7e5".to_owned(),
            white_ms: 298_000,
            black_ms: 300_000,
            turn: "white".to_owned(),
        };
        let line = message.encode().expect("encode");
        assert!(!line.contains('\n'));
        assert_eq!(OnlineMessage::decode(&line).expect("decode"), message);
    }

    #[test]
    fn chat_messages_round_trip() {
        let message = OnlineMessage::Chat {
            id: None,
            text: "good game".to_owned(),
        };
        let line = message.encode().expect("encode");
        assert_eq!(OnlineMessage::decode(&line).expect("decode"), message);
        assert_eq!(message.id(), None);
    }

    #[test]
    fn variant_keys_round_trip() {
        for variant in [OnlineVariant::Standard, OnlineVariant::Chess960] {
            assert_eq!(OnlineVariant::from_key(variant.key()), Some(variant));
        }
    }
}
