//! Commands own accepted state; widgets will submit intent.

pub mod analysis;
pub mod annotation;
pub mod clock;
pub mod collection;
pub mod engine_change;
pub mod engine_options;
pub mod engine_session;
pub mod history;
pub mod material;
pub mod online;
pub mod review;
pub mod reviewer;
pub mod tournament;
pub mod tournament_run;
pub mod tournament_runner;
pub mod training;

use crate::{Error, adapters::notation, domain::Position};

/// One accepted move in the game tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveRecord {
    pub san: String,
    pub uci: String,
    pub position: Position,
}

#[derive(Debug, Default)]
pub struct Session {
    start: Position,
    accepted: Position,
    history: Vec<MoveRecord>,
    inspected: Option<usize>,
    variation: Option<Variation>,
    clock: Option<crate::application::clock::Clock>,
    /// Remaining time after each move played with a clock.
    clock_history: Vec<crate::application::clock::ClockSnapshot>,
    /// Clock data loaded with a reviewed game.
    recorded_clock: Option<crate::application::clock::RecordedClock>,
    /// Whether the session currently holds a game loaded from history.
    reviewing_history: bool,
    /// The side that ran out of time, when the game ended on the clock.
    timed_out: Option<crate::application::clock::Side>,
    /// A result agreed or announced outside the position, such as resignation.
    forced_result: Option<String>,
    /// Set when playing a non-standard variant.
    variant: Option<crate::domain::variants::VariantPositionState>,
}

impl Session {
    pub fn accepted_position(&self) -> &Position {
        &self.accepted
    }

    pub fn history(&self) -> &[MoveRecord] {
        &self.history
    }

    pub fn inspected_index(&self) -> Option<usize> {
        self.inspected
    }

    /// The starting position's FEN, when the game did not start from the
    /// standard position.
    ///
    /// Reviewing a recorded game needs this to replay it exactly.
    pub fn start_fen(&self) -> Option<String> {
        let standard = Position::default();
        (self.start != standard).then(|| self.start.fen())
    }

    pub fn play_coordinate_move(&mut self, text: &str) -> Result<(), Error> {
        if self.is_game_over() {
            return Err(Error::InvalidInput("the game is over".into()));
        }
        let next = self.accepted.play_uci(text)?;
        let san = self
            .accepted
            .san_for(text)
            .unwrap_or_else(|| text.to_owned());
        self.record(san, text.to_owned(), next);
        Ok(())
    }

    pub fn play_san_move(&mut self, text: &str) -> Result<(), Error> {
        if self.is_game_over() {
            return Err(Error::InvalidInput("the game is over".into()));
        }
        // Keep the move in both notations: the player reads SAN, while the
        // engine, the board badges and the review all speak UCI.
        let uci = self
            .accepted
            .uci_for(text)
            .unwrap_or_else(|| text.to_owned());
        let next = self.accepted.play_san(text)?;
        self.record(text.to_owned(), uci, next);
        Ok(())
    }

    fn record(&mut self, san: String, uci: String, next: Position) {
        self.history.push(MoveRecord {
            san,
            uci,
            position: next.clone(),
        });
        self.accepted = next;
        self.inspected = None;
        self.recorded_clock = None;
        self.reviewing_history = false;
        let snapshot = if let Some(clock) = self.clock.as_mut() {
            clock.complete_move();
            // A finished game stops the clock: no side is on the move.
            if self.accepted.is_game_over() {
                clock.pause();
            }
            Some(clock.snapshot())
        } else {
            None
        };
        if let Some(snapshot) = snapshot {
            self.clock_history.push(snapshot);
        }
    }

    /// Position currently shown: the inspected ply, or the live game.
    pub fn inspected_position(&self) -> &Position {
        match self.inspected {
            Some(ply) => self.position_at(ply).unwrap_or(&self.accepted),
            None => &self.accepted,
        }
    }

    /// Inspects a ply: 0 is the start position, `n` is after move `n`.
    pub fn inspect_ply(&mut self, ply: usize) -> Result<(), Error> {
        if ply > self.history.len() {
            return Err(Error::InvalidInput(format!("ply {ply} is not available")));
        }
        self.inspected = if ply == self.history.len() {
            None
        } else {
            Some(ply)
        };
        Ok(())
    }

    /// Position at a ply: 0 is the start, `n` is after move `n`.
    pub fn position_at(&self, ply: usize) -> Option<&Position> {
        if ply == 0 {
            Some(&self.start)
        } else {
            self.history.get(ply - 1).map(|record| &record.position)
        }
    }

    pub fn step_back(&mut self) -> Result<(), Error> {
        let current = self.inspected.unwrap_or(self.history.len());
        self.inspected = Some(current.saturating_sub(1));
        Ok(())
    }

    pub fn step_forward(&mut self) -> Result<(), Error> {
        let current = self.inspected.unwrap_or(self.history.len());
        let next = (current + 1).min(self.history.len());
        self.inspected = if next == self.history.len() {
            None
        } else {
            Some(next)
        };
        Ok(())
    }

    pub fn to_start(&mut self) -> Result<(), Error> {
        self.inspected = Some(0);
        Ok(())
    }

    pub fn to_end(&mut self) -> Result<(), Error> {
        self.inspected = None;
        Ok(())
    }

    /// Displays a position produced outside this session, such as a
    /// tournament game between engines.
    ///
    /// The session's own game is replaced: the board must show what is being
    /// played, not a stale position from before. The move history is kept so
    /// the move list reflects the game being watched.
    pub fn show_external_position(&mut self, position: Position) {
        self.accepted = position;
        self.inspected = None;
        self.variation = None;
        self.variant = None;
    }

    /// Replaces the session with an external game, including its move list.
    ///
    /// Use this when a game starts; use [`Self::show_external_position`] for
    /// each subsequent position so the history accumulates.
    pub fn start_external_game(&mut self, start: Position) {
        self.start = start.clone();
        self.accepted = start;
        self.history.clear();
        self.inspected = None;
        self.variation = None;
        self.clock = None;
        self.clock_history.clear();
        self.recorded_clock = None;
        self.reviewing_history = false;
        self.timed_out = None;
        self.forced_result = None;
        self.variant = None;
    }

    /// Appends a move to the external game's history.
    pub fn record_external_move(&mut self, san: &str, position: Position) {
        self.history.push(MoveRecord {
            san: san.to_owned(),
            uci: String::new(),
            position: position.clone(),
        });
        self.accepted = position;
        self.inspected = None;
    }

    /// Rebuilds the move list for an external game.
    ///
    /// The final position is supplied separately because the history only
    /// carries move names, not the position after each one.
    pub fn replace_external_history(&mut self, moves: &[String], final_position: Position) {
        self.history = moves
            .iter()
            .map(|san| MoveRecord {
                san: san.clone(),
                uci: String::new(),
                position: final_position.clone(),
            })
            .collect();
        self.accepted = final_position;
        self.inspected = None;
    }

    /// Starts a fresh game from the standard starting position.
    ///
    /// Clears the move history, any variation, and the clock.
    pub fn new_game(&mut self) {
        self.start = Position::default();
        self.accepted = Position::default();
        self.history.clear();
        self.inspected = None;
        self.variation = None;
        self.clock = None;
        self.clock_history.clear();
        self.recorded_clock = None;
        self.reviewing_history = false;
        self.timed_out = None;
        self.forced_result = None;
        self.variant = None;
    }

    /// Starts a game in a variant.
    pub fn new_variant_game(&mut self, variant: shakmaty::variant::Variant) {
        self.new_game();
        if variant != shakmaty::variant::Variant::Chess {
            self.variant = Some(crate::domain::variants::VariantPositionState::start(
                variant,
            ));
        }
    }

    /// Starts a Chess960 game from a Sharnagl index.
    pub fn new_chess960_game(&mut self, index: u32) {
        self.new_game();
        let position = Position::chess960_start(index);
        self.start = position.clone();
        self.accepted = position;
    }

    /// Starts a game from a selected variant profile.
    pub fn new_profile_game(
        &mut self,
        profile: crate::domain::variants::VariantProfile,
        chess960_index: u32,
    ) {
        if profile.chess960 {
            self.new_chess960_game(chess960_index);
        } else {
            self.new_variant_game(profile.variant);
        }
    }

    /// Whether the active game uses Chess960 rules.
    pub fn is_chess960(&self) -> bool {
        self.variant.is_none() && self.accepted.is_chess960()
    }

    /// The active variant, when one is being played.
    pub fn variant(&self) -> Option<&crate::domain::variants::VariantPositionState> {
        self.variant.as_ref()
    }

    /// Plays a move in the active variant, including drops.
    pub fn play_variant_move(&mut self, text: &str) -> Result<(), Error> {
        if self.is_variant_game_over() {
            return Err(Error::InvalidInput("the game is over".into()));
        }
        let Some(variant) = self.variant.as_ref() else {
            return Err(Error::InvalidInput("no variant game is active".into()));
        };
        let next = variant.play_uci(text)?;
        self.variant = Some(next);
        self.inspected = None;
        Ok(())
    }

    /// Whether the active game has ended, variant-aware.
    pub fn is_variant_game_over(&self) -> bool {
        if self.timed_out.is_some() || self.forced_result.is_some() {
            return true;
        }
        match &self.variant {
            Some(variant) => variant.is_game_over(),
            None => self.is_game_over(),
        }
    }

    /// Legal destinations for a square, variant-aware.
    pub fn legal_targets(&self, from: usize) -> Vec<usize> {
        match &self.variant {
            Some(variant) => variant.legal_targets(from),
            None => self.inspected_position().legal_targets(from),
        }
    }

    /// Whether a move is a promotion, variant-aware.
    pub fn is_promotion(&self, from: usize, to: usize) -> bool {
        match &self.variant {
            Some(variant) => variant.is_promotion(from, to),
            None => self.accepted_position().is_promotion(from, to),
        }
    }

    /// Restarts the current game from its starting position.
    ///
    /// Keeps the start position (including any edited setup) but discards all
    /// moves, variations, and the clock.
    pub fn restart(&mut self) {
        self.accepted = self.start.clone();
        self.history.clear();
        self.inspected = None;
        self.variation = None;
        self.clock = None;
        self.clock_history.clear();
        self.recorded_clock = None;
        self.reviewing_history = false;
        self.timed_out = None;
        self.forced_result = None;
        // A variant game restarts in its own variant, not the standard start.
        if let Some(variant) = &self.variant {
            self.variant = Some(crate::domain::variants::VariantPositionState::start(
                variant.variant,
            ));
        }
    }

    pub fn import_fen(&mut self, text: &str) -> Result<(), Error> {
        let position = notation::parse_fen(text)?;
        self.start = position.clone();
        self.accepted = position;
        self.history.clear();
        self.inspected = None;
        self.variation = None;
        self.clock = None;
        self.clock_history.clear();
        self.recorded_clock = None;
        self.reviewing_history = false;
        self.timed_out = None;
        self.forced_result = None;
        Ok(())
    }

    /// Sets or clears a piece on the live position, starting a fresh game.
    ///
    /// Editing discards the move history: the edited position becomes the new
    /// start. This matches the authoring contract — local edits never emit
    /// server commands.
    pub fn edit_square(&mut self, index: usize, piece: Option<(char, bool)>) -> Result<(), Error> {
        let edited = self.accepted.with_piece(index, piece)?;
        self.start = edited.clone();
        self.accepted = edited;
        self.history.clear();
        self.inspected = None;
        self.variation = None;
        Ok(())
    }

    /// Flips the side to move on the live position.
    pub fn set_turn(&mut self, white: bool) -> Result<(), Error> {
        let edited = self.accepted.with_turn(white)?;
        self.start = edited.clone();
        self.accepted = edited;
        self.history.clear();
        self.inspected = None;
        self.variation = None;
        Ok(())
    }

    /// Whether it is white's turn in the live position.
    pub fn white_to_move(&self) -> bool {
        self.accepted.white_to_move()
    }

    /// Whether the live game has ended, by rule or on the clock.
    pub fn is_game_over(&self) -> bool {
        self.timed_out.is_some() || self.forced_result.is_some() || self.accepted.is_game_over()
    }

    /// The game result, when the game has ended.
    pub fn outcome(&self) -> Option<String> {
        if let Some(result) = &self.forced_result {
            return Some(result.clone());
        }
        if let Some(side) = self.timed_out {
            return Some(
                match side {
                    crate::application::clock::Side::White => "0-1",
                    crate::application::clock::Side::Black => "1-0",
                }
                .to_owned(),
            );
        }
        self.accepted.outcome()
    }

    /// Ends the game with an agreed or declared result, such as resignation.
    pub fn finish_with(&mut self, result: &str) {
        if self.is_game_over() {
            return;
        }
        self.forced_result = Some(result.to_owned());
        if let Some(clock) = self.clock.as_mut() {
            clock.pause();
        }
    }

    /// Replaces the clock with authoritative values from an online host.
    pub fn sync_clock(
        &mut self,
        white: std::time::Duration,
        black: std::time::Duration,
        turn: crate::application::clock::Side,
        running: bool,
    ) {
        if let Some(clock) = self.clock.as_mut() {
            clock.set_state(white, black, turn, running);
        }
    }

    /// Ends the game because a side ran out of time.
    pub fn timeout(&mut self, side: crate::application::clock::Side) {
        if self.is_game_over() {
            return;
        }
        self.timed_out = Some(side);
        if let Some(clock) = self.clock.as_mut() {
            clock.pause();
        }
    }

    /// Starts a clock for the current game.
    pub fn start_clock(&mut self, control: crate::application::clock::TimeControl) {
        self.clock = Some(crate::application::clock::Clock::new(
            control,
            self.accepted.white_to_move(),
        ));
        self.clock_history.clear();
        self.recorded_clock = None;
        self.reviewing_history = false;
        self.timed_out = None;
        self.forced_result = None;
    }

    pub fn clock(&self) -> Option<&crate::application::clock::Clock> {
        self.clock.as_ref()
    }

    pub fn clock_mut(&mut self) -> Option<&mut crate::application::clock::Clock> {
        self.clock.as_mut()
    }

    /// The clock to show while reviewing a recorded game.
    ///
    /// Returns the times after the inspected move, at the start for ply 0, and
    /// the side to move in that position.
    pub fn review_clock(
        &self,
    ) -> Option<(
        crate::application::clock::ClockSnapshot,
        crate::application::clock::Side,
    )> {
        let recorded = self.recorded_clock.as_ref()?;
        let index = self.inspected.unwrap_or(self.history.len());
        let snapshot = if index == 0 {
            let start = recorded.control.starting_time();
            crate::application::clock::ClockSnapshot {
                white: start,
                black: start,
            }
        } else {
            *recorded.after.get(index - 1)?
        };
        let turn = if self.position_at(index)?.white_to_move() {
            crate::application::clock::Side::White
        } else {
            crate::application::clock::Side::Black
        };
        Some((snapshot, turn))
    }

    /// Attaches clock data from a stored game after replaying it.
    pub fn set_recorded_clock(&mut self, clock: Option<crate::application::clock::RecordedClock>) {
        self.recorded_clock = clock;
        self.reviewing_history = true;
    }

    /// Whether the shown game was loaded from history rather than played.
    pub fn is_reviewing_history(&self) -> bool {
        self.reviewing_history
    }

    /// Stops the clock, e.g. when the game ends.
    pub fn stop_clock(&mut self) {
        if let Some(clock) = self.clock.as_mut() {
            clock.pause();
        }
    }

    pub fn status_text(&self) -> String {
        let shown = self.inspected_position().fen();
        match self.inspected {
            Some(index) => format!("Inspecting ply {index} — {shown}"),
            None => shown,
        }
    }

    /// Replaces the session with an imported game.
    pub fn load_game(&mut self, game: &crate::adapters::pgn::Game) -> Result<(), Error> {
        let start = match game.tag("FEN") {
            Some(fen) => Position::from_fen(fen)?,
            None => Position::default(),
        };
        let mut position = start.clone();
        let mut history = Vec::with_capacity(game.moves.len());
        for san in &game.moves {
            let next = position.play_san(san)?;
            history.push(MoveRecord {
                san: san.clone(),
                uci: String::new(),
                position: next.clone(),
            });
            position = next;
        }
        self.start = start;
        self.accepted = position;
        self.history = history;
        self.inspected = None;
        self.variation = None;
        self.clock = None;
        self.clock_history.clear();
        self.recorded_clock = None;
        self.reviewing_history = false;
        self.timed_out = None;
        self.forced_result = None;
        Ok(())
    }

    /// Plays a move from the inspected position, starting a variation.
    ///
    /// The main line is preserved; the variation is a separate branch that can
    /// be reverted. Playing from the live end of the main line extends it.
    pub fn play_variation_move(&mut self, text: &str) -> Result<(), Error> {
        if self.is_game_over() {
            return Err(Error::InvalidInput("the game is over".into()));
        }
        let base = self.inspected.unwrap_or(self.history.len());
        if base == self.history.len() {
            // At the live end: this is a normal move.
            return self
                .play_coordinate_move(text)
                .or_else(|_| self.play_san_move(text));
        }

        let from = self
            .position_at(base)
            .cloned()
            .ok_or_else(|| Error::InvalidInput("no position to branch from".into()))?;
        let next = from.play_uci(text).or_else(|_| from.play_san(text))?;
        let san = from.san_for(text).unwrap_or_else(|| text.to_owned());

        self.variation = Some(Variation {
            base,
            moves: vec![MoveRecord {
                san,
                uci: text.to_owned(),
                position: next,
            }],
        });
        Ok(())
    }

    /// Whether a variation is currently active.
    pub fn has_variation(&self) -> bool {
        self.variation.is_some()
    }

    /// Discards the active variation and returns to the main line.
    pub fn revert_variation(&mut self) -> Result<(), Error> {
        if self.variation.take().is_none() {
            return Err(Error::InvalidInput("no variation to revert".into()));
        }
        Ok(())
    }

    /// The variation's moves, when one is active.
    pub fn variation_moves(&self) -> &[MoveRecord] {
        self.variation
            .as_ref()
            .map(|variation| variation.moves.as_slice())
            .unwrap_or(&[])
    }

    /// The ply the active variation branches from.
    pub fn variation_base(&self) -> Option<usize> {
        self.variation.as_ref().map(|variation| variation.base)
    }

    /// Describes the current game as a history entry.
    ///
    /// Returns `None` when nothing has been played.
    pub fn to_history_entry(
        &self,
        source: &str,
    ) -> Option<crate::application::history::HistoryEntry> {
        if self.history.is_empty() {
            return None;
        }
        let result = self.outcome().unwrap_or_else(|| "*".to_owned());
        let clock = self.clock.as_ref().and_then(|clock| {
            (self.clock_history.len() == self.history.len()).then(|| {
                crate::application::clock::RecordedClock {
                    control: clock.control(),
                    after: self.clock_history.clone(),
                }
            })
        });
        Some(crate::application::history::HistoryEntry {
            source: source.to_owned(),
            white: "White".to_owned(),
            black: "Black".to_owned(),
            result,
            moves: self
                .history
                .iter()
                .map(|record| record.san.clone())
                .collect(),
            start_fen: (self.start.fen() != Position::default().fen()).then(|| self.start.fen()),
            clock,
            review: None,
        })
    }

    /// Replaces the session with an imported game.
    pub fn to_game(&self) -> crate::adapters::pgn::Game {
        let mut tags = vec![
            ("Event".to_owned(), "Rusty Castle".to_owned()),
            ("Result".to_owned(), "*".to_owned()),
        ];
        if self.start.fen() != Position::default().fen() {
            tags.push(("SetUp".to_owned(), "1".to_owned()));
            tags.push(("FEN".to_owned(), self.start.fen()));
        }
        crate::adapters::pgn::Game {
            tags,
            moves: self
                .history
                .iter()
                .map(|record| record.san.clone())
                .collect(),
            result: Some("*".to_owned()),
        }
    }
}

/// A branch played from an earlier ply, kept separate from the main line.
#[derive(Clone, Debug)]
struct Variation {
    base: usize,
    moves: Vec<MoveRecord>,
}
