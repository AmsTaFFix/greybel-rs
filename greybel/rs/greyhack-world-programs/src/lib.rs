#![deny(clippy::await_holding_refcell_ref)]

mod error;
mod object;
mod program;
mod state;
mod trees;

pub mod protocol;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod world_provider;
}

pub use error::{RouteError, RouteResult};
pub use object::{
    Handle, ObjectClass, ObjectIdentity, ObjectReach, ObjectTable, ObjectTableHandle,
};
pub use program::{
    ClientProgramEnd, Process, Program, ProgramEnd, ProgramKind, ProgramTree,
    RouteEffect as RouteEffects, Stage, TerminalConnection, TerminalInfo, TerminalStack,
};
pub use state::StateMap;
pub use trees::{ProgramTreePool, TreeId};
