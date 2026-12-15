//! Protocol state machines will share process lifecycle infrastructure.

use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    Uci,
    Cecp,
}

pub fn initialization_commands(protocol: Protocol) -> Result<Vec<String>, Error> {
    Ok(match protocol {
        Protocol::Uci => vec!["uci".into()],
        Protocol::Cecp => vec!["xboard".into(), "protover 2".into()],
    })
}
