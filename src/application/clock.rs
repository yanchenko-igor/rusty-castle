//! Chess clocks: sessions, increments, fixed-per-move, and pause.
//!
//! Time is supplied by the caller so tests are deterministic; the UI drives
//! it from a timer. No wall-clock reads happen here.

use std::time::Duration;

use crate::Error;

/// How a player's time is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeControl {
    /// A base time plus an increment added after each move.
    Incremental { base: Duration, increment: Duration },
    /// A fixed allowance per move, reset after each move.
    PerMove(Duration),
}

/// Which side a clock belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    White,
    Black,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Self::White => Self::Black,
            Self::Black => Self::White,
        }
    }
}

/// A running clock for both sides.
#[derive(Clone, Debug)]
pub struct Clock {
    control: TimeControl,
    white: Duration,
    black: Duration,
    turn: Side,
    running: bool,
    /// Time owed to the side that just moved, applied on the next move.
    pending_increment: Duration,
}

impl Clock {
    pub fn new(control: TimeControl, white_to_move: bool) -> Self {
        let (white, black) = match control {
            TimeControl::Incremental { base, .. } => (base, base),
            TimeControl::PerMove(allowance) => (allowance, allowance),
        };
        Self {
            control,
            white,
            black,
            turn: if white_to_move {
                Side::White
            } else {
                Side::Black
            },
            running: false,
            pending_increment: Duration::ZERO,
        }
    }

    pub fn control(&self) -> TimeControl {
        self.control
    }

    pub fn turn(&self) -> Side {
        self.turn
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn remaining(&self, side: Side) -> Duration {
        match side {
            Side::White => self.white,
            Side::Black => self.black,
        }
    }

    /// Starts or resumes the clock.
    pub fn start(&mut self) {
        self.running = true;
    }

    /// Pauses the clock without changing whose turn it is.
    pub fn pause(&mut self) {
        self.running = false;
    }

    /// Advances the clock by `elapsed`, flagging a timeout.
    ///
    /// Returns `Err` when the side to move runs out of time.
    pub fn tick(&mut self, elapsed: Duration) -> Result<(), Error> {
        if !self.running {
            return Ok(());
        }
        let remaining = self.remaining(self.turn);
        if elapsed >= remaining {
            self.set_remaining(self.turn, Duration::ZERO);
            self.running = false;
            return Err(Error::InvalidInput(format!(
                "{:?} ran out of time",
                self.turn
            )));
        }
        self.set_remaining(self.turn, remaining - elapsed);
        Ok(())
    }

    /// Records that the side to move has completed a move.
    ///
    /// Adds the increment to the mover, then switches sides. For per-move
    /// controls the mover's allowance is reset instead.
    pub fn complete_move(&mut self) {
        let mover = self.turn;
        let remaining = self.remaining(mover) + self.pending_increment;
        self.set_remaining(mover, remaining);

        match self.control {
            TimeControl::Incremental { increment, .. } => {
                let updated = self.remaining(mover) + increment;
                self.set_remaining(mover, updated);
                self.pending_increment = Duration::ZERO;
            }
            TimeControl::PerMove(allowance) => {
                self.set_remaining(mover, allowance);
                self.pending_increment = Duration::ZERO;
            }
        }

        self.turn = self.turn.other();
    }

    fn set_remaining(&mut self, side: Side, value: Duration) {
        match side {
            Side::White => self.white = value,
            Side::Black => self.black = value,
        }
    }
}
