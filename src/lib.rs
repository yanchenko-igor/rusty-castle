use std::fmt;

pub mod adapters;
pub mod application;
pub mod domain;
pub mod presentation;

/// Explicit scaffold failure; never report unimplemented behavior as success.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    NotImplemented(&'static str),
    InvalidInput(String),
    IllegalMove(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotImplemented(scope) => write!(f, "not implemented: {scope}"),
            Self::InvalidInput(message) => write!(f, "invalid input: {message}"),
            Self::IllegalMove(message) => write!(f, "illegal move: {message}"),
        }
    }
}

impl std::error::Error for Error {}
