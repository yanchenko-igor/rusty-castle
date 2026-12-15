//! Game annotation: comments and numeric annotation glyphs on moves.

use crate::Error;

/// A numeric annotation glyph, stored as its PGN `$n` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nag(pub u8);

impl Nag {
    pub const GOOD: Nag = Nag(1);
    pub const MISTAKE: Nag = Nag(2);
    pub const BRILLIANT: Nag = Nag(3);
    pub const BLUNDER: Nag = Nag(4);
    pub const INTERESTING: Nag = Nag(5);
    pub const DUBIOUS: Nag = Nag(6);

    /// The conventional symbol for well-known glyphs.
    pub fn symbol(self) -> Option<&'static str> {
        match self.0 {
            1 => Some("!"),
            2 => Some("?"),
            3 => Some("!!"),
            4 => Some("??"),
            5 => Some("!?"),
            6 => Some("?!"),
            _ => None,
        }
    }
}

/// Annotation attached to one ply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Annotation {
    pub comment: Option<String>,
    pub nags: Vec<Nag>,
}

impl Annotation {
    pub fn is_empty(&self) -> bool {
        self.comment.is_none() && self.nags.is_empty()
    }
}

/// Annotations keyed by ply index (0 = after the first move).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Annotations {
    entries: Vec<Annotation>,
}

impl Annotations {
    pub fn get(&self, ply: usize) -> Option<&Annotation> {
        self.entries.get(ply).filter(|entry| !entry.is_empty())
    }

    /// Sets the comment for a ply, creating the entry as needed.
    pub fn set_comment(&mut self, ply: usize, comment: &str) {
        self.ensure(ply).comment = Some(comment.to_owned());
    }

    pub fn clear_comment(&mut self, ply: usize) {
        if let Some(entry) = self.entries.get_mut(ply) {
            entry.comment = None;
        }
    }

    /// Adds a glyph to a ply, ignoring duplicates.
    pub fn add_nag(&mut self, ply: usize, nag: Nag) {
        let entry = self.ensure(ply);
        if !entry.nags.contains(&nag) {
            entry.nags.push(nag);
        }
    }

    pub fn remove_nag(&mut self, ply: usize, nag: Nag) {
        if let Some(entry) = self.entries.get_mut(ply) {
            entry.nags.retain(|existing| *existing != nag);
        }
    }

    /// Renders the annotation as PGN comment and glyph text.
    pub fn render(&self, ply: usize) -> String {
        let Some(entry) = self.get(ply) else {
            return String::new();
        };
        let mut out = String::new();
        for nag in &entry.nags {
            match nag.symbol() {
                Some(symbol) => out.push_str(symbol),
                None => out.push_str(&format!("${}", nag.0)),
            }
        }
        if let Some(comment) = &entry.comment {
            out.push_str(&format!(" {{ {comment} }}"));
        }
        out
    }

    /// Rejects an annotation for a ply that does not exist.
    pub fn validate(&self, plies: usize) -> Result<(), Error> {
        if self.entries.len() > plies {
            return Err(Error::InvalidInput(format!(
                "annotation beyond the last ply ({plies})"
            )));
        }
        Ok(())
    }

    fn ensure(&mut self, ply: usize) -> &mut Annotation {
        while self.entries.len() <= ply {
            self.entries.push(Annotation::default());
        }
        &mut self.entries[ply]
    }
}
