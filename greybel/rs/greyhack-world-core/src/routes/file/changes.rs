use greyhack_world_programs::protocol::{Failure, FileChange, FileFailure, Outcome};

use super::{resolve, resolve_accessible_node, to_failure_outcome, to_file_change};
use crate::objects::FileRef;
use crate::routes::{OperationError, Result};
use crate::{ComputerId, DeletionOrigin, Node};

/// Copies commit synchronously; transfer time, progress, and `WaitResultDownload` are not simulated.
pub async fn copy(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
    folder: &str,
    name: &str,
) -> Result<(Outcome, Option<Node>)> {
    let Some(node) = resolve_accessible_node(world, file, false).await? else {
        return Ok((Outcome::Null, None));
    };

    Ok(
        match world
            .module::<crate::CoreModule>()
            .files
            .scripts
            .copy_entry(&node, &file.access.user, folder, name)
            .await?
        {
            Ok(copy) => {
                let replacement = (world
                    .module::<crate::CoreModule>()
                    .files
                    .lookup
                    .find_node(file.access.computer, file.node)
                    .await?
                    .is_none())
                .then_some(copy.node);
                let outcome = if copy.partial {
                    to_failure_outcome(FileFailure::PartialCopy)
                } else {
                    Outcome::True
                };

                (outcome, replacement)
            }
            Err(failure) => (
                Outcome::Failure(
                    <Failure as crate::routes::conversions::TryProtocolFrom<_>>::try_from(failure)
                        .map_err(OperationError::Script)?,
                ),
                None,
            ),
        },
    )
}

pub async fn r#move(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
    folder: &str,
    name: &str,
) -> Result<(Outcome, Option<Node>)> {
    let Some(node) = resolve_accessible_node(world, file, false).await? else {
        return Ok((Outcome::Null, None));
    };

    Ok(
        match world
            .module::<crate::CoreModule>()
            .files
            .scripts
            .move_entry(&node, &file.access.user, folder, name)
            .await?
        {
            Ok(node) => (Outcome::True, Some(node)),
            Err(failure) => (
                Outcome::Failure(
                    <Failure as crate::routes::conversions::TryProtocolFrom<_>>::try_from(failure)
                        .map_err(OperationError::Script)?,
                ),
                None,
            ),
        },
    )
}

pub async fn symlink(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
    folder: &str,
    name: &str,
) -> Result<Outcome> {
    let Some(node) = resolve_accessible_node(world, file, true).await? else {
        return Ok(Outcome::Null);
    };

    crate::routes::computer::to_creation_outcome(
        world
            .module::<crate::CoreModule>()
            .files
            .scripts
            .symlink_entry(&node, &file.access.user, folder, name)
            .await?,
    )
}

pub async fn rename(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
    name: &str,
) -> Result<(FileChange, Option<Node>)> {
    let Some(node) = resolve(world, file, false).await? else {
        return Ok(
            if world
                .module::<crate::CoreModule>()
                .networks
                .topology
                .find_computer(file.access.computer)
                .await?
                .is_none()
            {
                (FileChange::Null, None)
            } else {
                (
                    to_file_change(FileFailure::MissingFile(file.path.clone())),
                    None,
                )
            },
        );
    };

    Ok(
        match world
            .module::<crate::CoreModule>()
            .files
            .scripts
            .rename_entry(&node, &file.access.user, name)
            .await?
        {
            Ok(node) => (FileChange::Done, Some(node)),
            Err(failure) => (
                FileChange::Failure(
                    <Failure as crate::routes::conversions::TryProtocolFrom<_>>::try_from(failure)
                        .map_err(OperationError::Script)?,
                ),
                None,
            ),
        },
    )
}

pub async fn delete(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
    terminal: u64,
    last_shell: ComputerId,
) -> Result<FileChange> {
    let computer = file.access.computer;

    if world
        .module::<crate::CoreModule>()
        .networks
        .topology
        .find_computer(computer)
        .await?
        .is_none()
    {
        return Ok(FileChange::Null);
    }

    let Some(node) = resolve(world, file, false).await? else {
        return Ok(to_file_change(FileFailure::MissingFile(file.path.clone())));
    };
    let origin = DeletionOrigin {
        prev_ip: &file.access.prev_ip,
        path: &file.path,
        bounces: file.access.bounces,
        terminal,
        last_shell,
    };

    Ok(
        match world
            .module::<crate::CoreModule>()
            .files
            .scripts
            .delete_entry(&node, &file.access.user, &origin)
            .await?
        {
            Ok(true) => to_file_change(FileFailure::PartialDelete),
            Ok(false) => FileChange::Done,
            Err(failure) => FileChange::Failure(
                <Failure as crate::routes::conversions::TryProtocolFrom<_>>::try_from(failure)
                    .map_err(OperationError::Script)?,
            ),
        },
    )
}
