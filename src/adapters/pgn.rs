//! PGN import/export. Semantic round trips, not byte identity.

use std::io::Cursor;

use pgn_reader::{RawComment, RawTag, Reader, SanPlus, Skip, Visitor};

use crate::{Error, domain::Position};

/// One imported game: its tags, SAN move text, and resulting position.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Game {
    pub tags: Vec<(String, String)>,
    pub moves: Vec<String>,
    pub result: Option<String>,
}

impl Game {
    pub fn tag(&self, name: &str) -> Option<&str> {
        self.tags
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Replays the SAN moves from the game's start position.
    pub fn position(&self) -> Result<Position, Error> {
        let mut position = match self.tag("FEN") {
            Some(fen) => Position::from_fen(fen)?,
            None => Position::default(),
        };
        for san in &self.moves {
            position = position.play_san(san)?;
        }
        Ok(position)
    }
}

/// Parses every game in a PGN document. Malformed input is rejected whole.
pub fn parse_pgn(text: &str) -> Result<Vec<Game>, Error> {
    let mut reader = Reader::new(Cursor::new(text.as_bytes()));
    let mut collector = Collector::default();
    reader
        .visit_all_games(&mut collector)
        .map_err(|error| Error::InvalidInput(format!("PGN read failed: {error}")))?;
    if collector.games.is_empty() {
        return Err(Error::InvalidInput("no games found".into()));
    }
    if collector.games.iter().all(|game| game.moves.is_empty()) {
        return Err(Error::InvalidInput("no moves found".into()));
    }
    Ok(collector.games)
}

#[derive(Default)]
struct Collector {
    games: Vec<Game>,
}

impl Visitor for Collector {
    type Tags = Vec<(String, String)>;
    type Movetext = Game;
    type Output = ();

    fn begin_tags(&mut self) -> std::ops::ControlFlow<Self::Output, Self::Tags> {
        std::ops::ControlFlow::Continue(Vec::new())
    }

    fn tag(
        &mut self,
        tags: &mut Self::Tags,
        name: &[u8],
        value: RawTag<'_>,
    ) -> std::ops::ControlFlow<Self::Output> {
        tags.push((
            String::from_utf8_lossy(name).into_owned(),
            value.decode_utf8_lossy().into_owned(),
        ));
        std::ops::ControlFlow::Continue(())
    }

    fn begin_movetext(
        &mut self,
        tags: Self::Tags,
    ) -> std::ops::ControlFlow<Self::Output, Self::Movetext> {
        std::ops::ControlFlow::Continue(Game {
            tags,
            ..Game::default()
        })
    }

    fn san(
        &mut self,
        movetext: &mut Self::Movetext,
        san_plus: SanPlus,
    ) -> std::ops::ControlFlow<Self::Output> {
        movetext.moves.push(san_plus.to_string());
        std::ops::ControlFlow::Continue(())
    }

    fn comment(
        &mut self,
        _movetext: &mut Self::Movetext,
        _comment: RawComment<'_>,
    ) -> std::ops::ControlFlow<Self::Output> {
        std::ops::ControlFlow::Continue(())
    }

    fn begin_variation(
        &mut self,
        _movetext: &mut Self::Movetext,
    ) -> std::ops::ControlFlow<Self::Output, Skip> {
        std::ops::ControlFlow::Continue(Skip(true))
    }

    fn outcome(
        &mut self,
        movetext: &mut Self::Movetext,
        outcome: pgn_reader::Outcome,
    ) -> std::ops::ControlFlow<Self::Output> {
        movetext.result = Some(outcome.to_string());
        std::ops::ControlFlow::Continue(())
    }

    fn end_game(&mut self, movetext: Self::Movetext) -> Self::Output {
        self.games.push(movetext);
    }
}

/// Serializes games back to PGN text.
pub fn write_pgn(games: &[Game]) -> String {
    let mut out = String::new();
    for game in games {
        for (name, value) in &game.tags {
            out.push_str(&format!("[{name} \"{value}\"]\n"));
        }
        out.push('\n');
        for (index, san) in game.moves.iter().enumerate() {
            if index % 2 == 0 {
                out.push_str(&format!("{}. ", index / 2 + 1));
            }
            out.push_str(san);
            out.push(' ');
        }
        out.push_str(game.result.as_deref().unwrap_or("*"));
        out.push_str("\n\n");
    }
    out
}
