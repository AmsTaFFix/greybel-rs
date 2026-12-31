use greyhack_behaviour::{FileData, Permission};

use super::{resolve, resolve_accessible_node};
use crate::Node;
use crate::objects::FileRef;
use crate::routes::{Result, find_node};

pub async fn path(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
    original: bool,
) -> Result<Option<String>> {
    if world
        .module::<crate::CoreModule>()
        .networks
        .topology
        .find_computer(file.access.computer)
        .await?
        .is_none()
    {
        return Ok(None);
    }

    if !original {
        return Ok(Some(file.path.clone()));
    }

    Ok(find_node(world, file).await?.map(|node| {
        if node.is_symlink() {
            node.symlink
        } else {
            file.path.clone()
        }
    }))
}

pub async fn parent(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
) -> Result<Option<Node>> {
    let Some(node) = resolve(world, file, true).await? else {
        return Ok(None);
    };
    let Some(parent) = node.parent else {
        return Ok(None);
    };

    Ok(world
        .module::<crate::CoreModule>()
        .files
        .lookup
        .find_node(node.computer, parent)
        .await?)
}

pub async fn name(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
) -> Result<Option<String>> {
    Ok(resolve(world, file, false)
        .await?
        .map(|node| node.name().to_owned()))
}

pub async fn is_folder(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
) -> Result<Option<bool>> {
    Ok(resolve(world, file, true)
        .await?
        .map(|node| node.is_folder()))
}

pub async fn is_symlink(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
) -> Result<Option<bool>> {
    Ok(resolve(world, file, false)
        .await?
        .map(|node| node.is_symlink()))
}

pub async fn size(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
) -> Result<Option<String>> {
    let Some(node) = resolve(world, file, false).await? else {
        return Ok(None);
    };

    Ok(Some(
        world
            .module::<crate::CoreModule>()
            .files
            .sizes
            .calculate_size(&node, false)
            .await?
            .to_string(),
    ))
}

pub async fn date(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
) -> Result<Option<String>> {
    Ok(resolve(world, file, false)
        .await?
        .map(|node| greyhack_behaviour::format_file_date(node.timestamp)))
}

pub async fn is_binary(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
) -> Result<Option<bool>> {
    Ok(resolve(world, file, true)
        .await?
        .map(|node| node.data().is_none_or(FileData::is_binary)))
}

pub async fn allow_import(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
) -> Result<bool> {
    Ok(resolve(world, file, true)
        .await?
        .and_then(|node| node.data().cloned())
        .is_some_and(|data| data.allow_import))
}

pub async fn permissions(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
) -> Result<Option<String>> {
    Ok(resolve(world, file, true)
        .await?
        .map(|node| node.permissions.to_string()))
}

pub async fn owner(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
) -> Result<Option<String>> {
    Ok(resolve(world, file, true).await?.map(|node| node.owner))
}

pub async fn group(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
) -> Result<Option<String>> {
    Ok(resolve(world, file, true).await?.map(|node| node.group))
}

pub async fn has_permission(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &FileRef,
    permission: &str,
) -> Result<Option<bool>> {
    let Some(node) = resolve_accessible_node(world, file, true).await? else {
        return Ok(None);
    };
    let Some(permission) = Permission::from_mode(permission) else {
        return Ok(None);
    };

    Ok(Some(
        world
            .module::<crate::CoreModule>()
            .files
            .permissions
            .has_user_permission(node.computer, &file.access.user, &node, permission)
            .await?,
    ))
}
