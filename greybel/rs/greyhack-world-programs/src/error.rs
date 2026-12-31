use crate::protocol::ScriptFailure;

#[derive(Debug, thiserror::Error)]
pub enum RouteError<E> {
    #[error("{0:?}")]
    Script(ScriptFailure),
    #[error(transparent)]
    World(E),
    #[error("unknown object")]
    UnknownObject,
}

impl<E> From<E> for RouteError<E> {
    fn from(error: E) -> Self {
        Self::World(error)
    }
}

pub type RouteResult<T, E> = std::result::Result<T, RouteError<E>>;
