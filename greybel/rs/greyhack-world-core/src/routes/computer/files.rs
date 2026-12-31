use greyhack_world_programs::protocol::{Failure, Outcome};

use crate::objects::Access;
use crate::routes::{OperationError, Result};
use crate::{Node, ScriptFileFailure};

pub async fn file(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    access: &Access,
    path: &str,
) -> Result<Option<Node>> {
    if world
        .module::<crate::CoreModule>()
        .computers
        .users
        .find_user(access.computer, &access.user)
        .await?
        .is_none()
    {
        return Ok(None);
    }

    Ok(world
        .module::<crate::CoreModule>()
        .files
        .lookup
        .find_entry(access.computer, path, false)
        .await?)
}

pub fn to_creation_outcome(result: std::result::Result<(), ScriptFileFailure>) -> Result<Outcome> {
    Ok(match result {
        Ok(()) => Outcome::True,
        Err(failure) => Outcome::Failure(
            <Failure as crate::routes::conversions::TryProtocolFrom<_>>::try_from(failure)
                .map_err(OperationError::Script)?,
        ),
    })
}

pub async fn touch(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    access: &Access,
    folder: &str,
    name: &str,
) -> Result<Outcome> {
    match world
        .module::<crate::CoreModule>()
        .files
        .scripts
        .touch_file(access.computer, &access.user, folder, name)
        .await?
    {
        None => Ok(Outcome::Null),
        Some(result) => to_creation_outcome(result),
    }
}

pub async fn create_folder(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    access: &Access,
    folder: &str,
    name: &str,
) -> Result<Outcome> {
    match world
        .module::<crate::CoreModule>()
        .files
        .scripts
        .create_folder(access.computer, &access.user, folder, name)
        .await?
    {
        None => Ok(Outcome::Null),
        Some(result) => to_creation_outcome(result),
    }
}
