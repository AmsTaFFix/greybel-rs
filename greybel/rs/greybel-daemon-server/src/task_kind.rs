use std::fmt;

use crate::protocol::client::TaskKind;

impl fmt::Display for TaskKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Run => "run",
            Self::Build => "build",
            Self::Doctor => "doctor",
            Self::World => "world",
            Self::WorldAdmin => "world-admin",
            Self::GameWatch => "game-watch",
        })
    }
}
