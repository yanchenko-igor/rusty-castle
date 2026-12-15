//! Game collections: multi-game browsing, filtering, and export.

use crate::adapters::pgn::Game;

/// A filter over a collection's games.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// Match games whose White or Black tag contains this text.
    pub player: Option<String>,
    /// Match games whose Event tag contains this text.
    pub event: Option<String>,
    /// Match games with this exact result.
    pub result: Option<String>,
}

impl Filter {
    pub fn matches(&self, game: &Game) -> bool {
        if let Some(player) = &self.player {
            let needle = player.to_lowercase();
            let white = game.tag("White").unwrap_or("").to_lowercase();
            let black = game.tag("Black").unwrap_or("").to_lowercase();
            if !white.contains(&needle) && !black.contains(&needle) {
                return false;
            }
        }
        if let Some(event) = &self.event {
            let needle = event.to_lowercase();
            let value = game.tag("Event").unwrap_or("").to_lowercase();
            if !value.contains(&needle) {
                return false;
            }
        }
        if let Some(result) = &self.result
            && game.result.as_deref() != Some(result.as_str())
        {
            return false;
        }
        true
    }
}

/// An ordered set of games with selection and filtering.
#[derive(Clone, Debug, Default)]
pub struct Collection {
    games: Vec<Game>,
    selected: Option<usize>,
}

impl Collection {
    pub fn new(games: Vec<Game>) -> Self {
        let selected = if games.is_empty() { None } else { Some(0) };
        Self { games, selected }
    }

    pub fn len(&self) -> usize {
        self.games.len()
    }

    pub fn is_empty(&self) -> bool {
        self.games.is_empty()
    }

    pub fn games(&self) -> &[Game] {
        &self.games
    }

    pub fn get(&self, index: usize) -> Option<&Game> {
        self.games.get(index)
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn select(&mut self, index: usize) -> Result<(), crate::Error> {
        if index >= self.games.len() {
            return Err(crate::Error::InvalidInput(format!(
                "game {index} is out of range"
            )));
        }
        self.selected = Some(index);
        Ok(())
    }

    pub fn selected_game(&self) -> Option<&Game> {
        self.selected.and_then(|index| self.games.get(index))
    }

    /// Appends games without replacing earlier records.
    pub fn append(&mut self, games: Vec<Game>) {
        let was_empty = self.games.is_empty();
        self.games.extend(games);
        if was_empty && !self.games.is_empty() {
            self.selected = Some(0);
        }
    }

    /// Indices of games matching a filter, in collection order.
    pub fn filter(&self, filter: &Filter) -> Vec<usize> {
        self.games
            .iter()
            .enumerate()
            .filter(|(_, game)| filter.matches(game))
            .map(|(index, _)| index)
            .collect()
    }

    /// The games matching a filter, for export.
    pub fn filtered(&self, filter: &Filter) -> Vec<Game> {
        self.games
            .iter()
            .filter(|game| filter.matches(game))
            .cloned()
            .collect()
    }

    /// Exports the selected game as PGN text.
    pub fn export_selected(&self) -> Option<String> {
        self.selected_game()
            .map(|game| crate::adapters::pgn::write_pgn(std::slice::from_ref(game)))
    }

    /// Exports every game matching a filter as PGN text.
    pub fn export_filtered(&self, filter: &Filter) -> String {
        crate::adapters::pgn::write_pgn(&self.filtered(filter))
    }
}
