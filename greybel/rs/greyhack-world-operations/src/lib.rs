#![deny(clippy::await_holding_refcell_ref)]

mod connection;
mod error;
mod server;

pub use error::{OperationError, Result};
pub use server::{TickOptions, WorldServer};
