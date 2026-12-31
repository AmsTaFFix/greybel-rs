#[cfg(not(target_family = "wasm"))]
pub(crate) mod tcp;

use std::any::Any;
use std::rc::Rc;

use futures_util::future::LocalBoxFuture;
use greybel_interpreter::Clock;
use greyscript_intrinsics::ServerConnection;

use crate::protocol::LaunchFailure;

pub type WorldFuture = LocalBoxFuture<'static, Result<LaunchWorld, LaunchFailure>>;

pub struct LaunchWorld {
    pub connection: ServerConnection,
    pub guard: Option<Box<dyn Any>>,
}

impl LaunchWorld {
    #[must_use]
    pub fn new(connection: ServerConnection) -> Self {
        Self {
            connection,
            guard: None,
        }
    }
}

pub trait WorldFactory<S> {
    fn create(
        &self,
        seed: &str,
        clock: Rc<dyn Clock>,
        scheduler: S,
    ) -> LocalBoxFuture<'static, LaunchWorld>;
}
