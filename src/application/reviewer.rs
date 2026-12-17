//! Reviewing a game move by move, without blocking the window.
//!
//! The worker answers questions the UI cannot: which positions a recorded game
//! passes through, and what the engine thinks of each. Everything here is
//! plain data so it can be tested without GTK.

use crate::{
    Error,
    adapters::engines::Protocol,
    application::{
        engine_session::EngineSession,
        review::{Review, Verdict},
    },
    domain::Position,
};

/// A game to review: the moves as played, in SAN and UCI.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// The starting position, when it was not the standard one.
    pub start_fen: Option<String>,
    /// The moves, in playing order.
    pub moves: Vec<(String, String)>,
}

impl Line {
    /// The starting position of the game.
    pub fn start(&self) -> Result<Position, Error> {
        match &self.start_fen {
            Some(fen) => Position::from_fen(fen),
            None => Ok(Position::default()),
        }
    }

    pub fn len(&self) -> usize {
        self.moves.len()
    }

    pub fn is_empty(&self) -> bool {
        self.moves.is_empty()
    }
}

/// Builds a reviewable line from SAN moves by replaying them from a start.
///
/// A recorded game stores SAN, because that is what a player reads, while the
/// engine speaks UCI. Replaying turns one into the other and gives every ply a
/// position to evaluate.
pub fn line_from_san(start_fen: Option<&str>, san_moves: &[String]) -> Result<Line, Error> {
    let start = match start_fen {
        Some(fen) => Position::from_fen(fen)?,
        None => Position::default(),
    };
    let mut position = start;
    let mut moves = Vec::with_capacity(san_moves.len());
    for san in san_moves {
        let uci = position
            .uci_for(san)
            .ok_or_else(|| Error::IllegalMove(san.clone()))?;
        position = position.play_san(san)?;
        moves.push((san.clone(), uci));
    }
    Ok(Line {
        start_fen: start_fen.map(str::to_owned),
        moves,
    })
}

/// The positions a line passes through: start first, then one per move.
pub fn positions(line: &Line) -> Result<Vec<Position>, Error> {
    let mut current = line.start()?;
    let mut out = Vec::with_capacity(line.len() + 1);
    out.push(current.clone());
    for (san, _) in &line.moves {
        current = current.play_san(san)?;
        out.push(current.clone());
    }
    Ok(out)
}

/// What a running review reports back to the UI.
pub enum Progress {
    /// A position has been evaluated, `done` of `total` so far.
    Evaluated { done: usize, total: usize },
    /// The review is complete.
    Done(Box<Review>),
    /// The review could not finish; the message is for the user.
    Failed(String),
}

/// Searches every position of a line and grades the moves.
///
/// `on_progress` is called from the worker thread for each finished position, so
/// the caller can do the thread-safe part (sending to a channel) and leave the
/// widgets alone.
pub fn review_line(
    command: &str,
    depth: u32,
    options: crate::application::engine_options::OptionValues,
    line: &Line,
    mut on_progress: impl FnMut(Progress),
) -> Result<Review, Error> {
    let positions = positions(line)?;
    let total = positions.len();
    let mut scores = Vec::with_capacity(total);
    let mut bests = Vec::with_capacity(total);

    let mut parts = command.split_whitespace();
    let binary = parts
        .next()
        .ok_or_else(|| Error::InvalidInput("empty engine command".into()))?;
    let args: Vec<&str> = parts.collect();
    let mut engine = EngineSession::launch(binary, &args, Protocol::Uci)?;
    engine.set_depth(depth);
    engine.set_options(options);
    let available = engine.read_options();
    engine.apply_options(&available)?;

    for (index, position) in positions.iter().enumerate() {
        let mut analysis = crate::application::analysis::Analysis::default();
        engine.request_analysis(position, depth)?;
        // A dead or silent engine must not hang the review.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            if engine.poll_analysis(&mut analysis) {
                break;
            }
            if std::time::Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let best = analysis.best();
        scores.push(best.map(|variation| variation.score));
        bests.push(best.and_then(|variation| variation.moves.first().cloned()));
        on_progress(Progress::Evaluated {
            done: index + 1,
            total,
        });
    }

    let _ = engine.shutdown();
    let review = Review::from_scores(&line.moves, &scores, &bests);
    on_progress(Progress::Done(Box::new(review.clone())));
    Ok(review)
}

/// The verdicts for a reviewed game, in ply order.
pub fn verdicts(review: &Review) -> Vec<Verdict> {
    review.verdicts().to_vec()
}
