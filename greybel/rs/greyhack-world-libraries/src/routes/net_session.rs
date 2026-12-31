use greyhack_behaviour::FileKind;
use greyhack_world_core::{ComputerId, RouterId};
use greyhack_world_router::RouteTable;

use crate::objects::{LibraryRef, MetaLibHandle, MetaLibRef, NetSessionRef, ObjectTableExt};
use crate::routes::Result;
use crate::routes::protocol::{
    NetSessionDumpLib, NetSessionGetNumConnGateway, NetSessionGetNumPortforward,
    NetSessionGetNumUsers, NetSessionIsAnyActiveUser, NetSessionIsRootActiveUser,
};

pub(crate) fn register<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: NetSessionDumpLib| {
            let world = &*ctx.modules;
            let session = ctx
                .trees
                .objects(call.tree)
                .net_session(message.net_session)?
                .clone();
            let library = match session {
                NetSessionRef::Service { file, origin } => MetaLibRef::File(LibraryRef {
                    access: file.access,
                    path: file.path,
                    origin,
                }),
                NetSessionRef::Router(kernel) => MetaLibRef::Kernel(kernel),
            };

            Ok(dump_lib(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .net_session(message.net_session)?,
            )
            .await?
            .then(|| ctx.trees.objects(call.tree).insert(MetaLibHandle(library))))
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: NetSessionGetNumUsers| {
            let world = &*ctx.modules;

            get_num_users(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .net_session(message.net_session)?,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: NetSessionGetNumPortforward| {
            let world = &*ctx.modules;

            get_num_portforward(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .net_session(message.net_session)?,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: NetSessionGetNumConnGateway| {
            let world = &*ctx.modules;

            get_num_conn_gateway(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .net_session(message.net_session)?,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: NetSessionIsAnyActiveUser| {
            let world = &*ctx.modules;

            is_any_active_user(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .net_session(message.net_session)?,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: NetSessionIsRootActiveUser| {
            let world = &*ctx.modules;

            is_root_active_user(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .net_session(message.net_session)?,
            )
            .await
        },
    );
}

async fn count(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    session: &NetSessionRef,
    router: impl AsyncFnOnce(RouterId) -> Result<usize>,
    computer: impl AsyncFnOnce(ComputerId) -> Result<usize>,
) -> Result<Option<u32>> {
    let count = match session {
        NetSessionRef::Router(kernel) => Some(router(kernel.router).await?),
        NetSessionRef::Service { .. } => match world
            .module::<crate::LibraryModule>()
            .metaxploit
            .session_computer(session)
            .await?
        {
            Some(id) => Some(computer(id).await?),
            None => None,
        },
    };

    Ok(count.map(|count| u32::try_from(count).unwrap_or(u32::MAX)))
}

pub async fn dump_lib(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    session: &NetSessionRef,
) -> Result<bool> {
    let exists = match session {
        NetSessionRef::Service { file, .. } => world
            .module::<greyhack_world_core::CoreModule>()
            .files
            .lookup
            .find_file(file.access.computer, &file.path, false)
            .await?
            .is_some_and(|node| {
                node.data()
                    .is_some_and(|data| data.kind == FileKind::Library)
            }),
        NetSessionRef::Router(kernel) => world
            .module::<greyhack_world_core::CoreModule>()
            .networks
            .routers
            .find_kernel_library(kernel.router)
            .await?
            .is_some(),
    };

    Ok(exists)
}

pub async fn get_num_users(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    session: &NetSessionRef,
) -> Result<Option<u32>> {
    let Some(computer) = world
        .module::<crate::LibraryModule>()
        .metaxploit
        .session_computer(session)
        .await?
    else {
        return Ok(None);
    };
    let count = world
        .module::<greyhack_world_core::CoreModule>()
        .computers
        .users
        .list_users(computer)
        .await?
        .len();

    Ok(Some(u32::try_from(count).unwrap_or(u32::MAX)))
}

pub async fn get_num_portforward(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    session: &NetSessionRef,
) -> Result<Option<u32>> {
    count(
        world,
        session,
        async |router| {
            Ok(world
                .module::<greyhack_world_core::CoreModule>()
                .networks
                .routers
                .count_router_port_forwards(router)
                .await?)
        },
        async |computer| {
            Ok(world
                .module::<greyhack_world_core::CoreModule>()
                .networks
                .routers
                .count_port_forwards_to(computer)
                .await?)
        },
    )
    .await
}

pub async fn get_num_conn_gateway(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    session: &NetSessionRef,
) -> Result<Option<u32>> {
    count(
        world,
        session,
        async |router| {
            Ok(world
                .module::<greyhack_world_core::CoreModule>()
                .networks
                .routers
                .count_router_gateway_connections(router)
                .await?)
        },
        async |computer| {
            Ok(world
                .module::<greyhack_world_core::CoreModule>()
                .networks
                .routers
                .count_gateway_connections(computer)
                .await?)
        },
    )
    .await
}

pub async fn is_any_active_user(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    session: &NetSessionRef,
) -> Result<Option<bool>> {
    let Some(computer) = world
        .module::<crate::LibraryModule>()
        .metaxploit
        .session_computer(session)
        .await?
    else {
        return Ok(None);
    };

    Ok(Some(
        world
            .module::<greyhack_world_core::CoreModule>()
            .computers
            .users
            .has_active_users(computer)
            .await?,
    ))
}

pub async fn is_root_active_user(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    session: &NetSessionRef,
) -> Result<Option<bool>> {
    let Some(computer) = world
        .module::<crate::LibraryModule>()
        .metaxploit
        .session_computer(session)
        .await?
    else {
        return Ok(None);
    };

    Ok(Some(
        world
            .module::<greyhack_world_core::CoreModule>()
            .computers
            .users
            .has_active_root_user(computer)
            .await?,
    ))
}
