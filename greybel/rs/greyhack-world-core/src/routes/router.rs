//! Grey Hack `RouterIntrinsics`.

use greyhack_world_programs::protocol::{
    DevicePortList, FirewallEntry, Port, PortService, RouterBssidName, RouterDevicePorts,
    RouterDevicesLanIp, RouterEssidName, RouterFirewallRules, RouterKernelVersion, RouterLocalIp,
    RouterNetSpeed, RouterPingPort, RouterPortInfo, RouterPublicIp, RouterUsedPorts, ScriptFailure,
};
use greyhack_world_router::{RouteContext, RouteTable};

use super::port::convert_port;
use crate::objects::ObjectTableExt;
use crate::routes::conversions::IntoProtocol;
use crate::routes::{OperationError, Result};
use crate::{PortLookup, Router, RouterId, TablePort};

pub(crate) fn register<
    W: greyhack_world_router::WorldContext<Computer = crate::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    register_router_identity::<W>(routes);
    register_router_ports::<W>(routes);
}

fn register_router_identity<
    W: greyhack_world_router::WorldContext<Computer = crate::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterPublicIp| {
            let world = &*ctx.modules;

            read_router(
                world,
                ctx.trees.objects(call.tree).router(message.router)?,
                |router| router.public_ip.clone(),
            )
            .await
        },
    );
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterLocalIp| {
            let world = &*ctx.modules;

            read_router(
                world,
                ctx.trees.objects(call.tree).router(message.router)?,
                |router| router.local_ip.clone(),
            )
            .await
        },
    );
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterEssidName| {
            let world = &*ctx.modules;

            Ok(world
                .module::<crate::CoreModule>()
                .networks
                .routers
                .read_essid_name(ctx.trees.objects(call.tree).router(message.router)?)
                .await?)
        },
    );
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterBssidName| {
            let world = &*ctx.modules;

            Ok(world
                .module::<crate::CoreModule>()
                .networks
                .routers
                .read_bssid_name(ctx.trees.objects(call.tree).router(message.router)?)
                .await?)
        },
    );
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterKernelVersion| {
            let world = &*ctx.modules;

            Ok(world
                .module::<crate::CoreModule>()
                .networks
                .routers
                .read_kernel_version(ctx.trees.objects(call.tree).router(message.router)?)
                .await?)
        },
    );
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterNetSpeed| {
            let world = &*ctx.modules;

            Ok(world
                .module::<crate::CoreModule>()
                .networks
                .settings
                .read_net_speed(ctx.trees.objects(call.tree).router(message.router)?)
                .await?)
        },
    );
}

fn register_router_ports<
    W: greyhack_world_router::WorldContext<Computer = crate::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterPortInfo<'static>| {
            let world = &*ctx.modules;

            port_info(
                world,
                ctx.trees.objects(call.tree).router(message.router)?,
                &message.lan_ip,
                message.internal_port,
            )
            .await
        },
    );
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterFirewallRules| {
            let world = &*ctx.modules;

            firewall_rules(world, ctx.trees.objects(call.tree).router(message.router)?).await
        },
    );
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterDevicesLanIp| {
            let world = &*ctx.modules;

            devices_lan_ip(world, ctx.trees.objects(call.tree).router(message.router)?).await
        },
    );
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterUsedPorts| {
            let world = &*ctx.modules;

            Ok(world
                .module::<crate::CoreModule>()
                .networks
                .routers
                .list_visible_table_ports(ctx.trees.objects(call.tree).router(message.router)?)
                .await?
                .map(|ports| ports.iter().map(convert_table_port).collect()))
        },
    );
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterPingPort| {
            let world = &*ctx.modules;

            Ok(world
                .module::<crate::CoreModule>()
                .networks
                .routers
                .find_table_port(
                    ctx.trees.objects(call.tree).router(message.router)?,
                    message.port,
                )
                .await?
                .as_ref()
                .map(convert_table_port))
        },
    );
    routes.read::<_, _, W, crate::WorldError>(
        async |ctx: &RouteContext<'_, W>, call, message: RouterDevicePorts<'static>| {
            let world = &*ctx.modules;
            let computer = ctx
                .trees
                .objects(call.tree)
                .session(
                    ctx.session(call)
                        .ok_or(OperationError::Script(ScriptFailure::ProgramEnded))?,
                )?
                .computer;

            Ok(
                match world
                    .module::<crate::CoreModule>()
                    .networks
                    .routers
                    .find_device_ports(
                        ctx.trees.objects(call.tree).router(message.router)?,
                        &message.address,
                        computer,
                    )
                    .await?
                {
                    PortLookup::Null => DevicePortList::Null,
                    PortLookup::Unreachable => DevicePortList::Unreachable,
                    PortLookup::Ports(ports) => {
                        DevicePortList::Ports(ports.iter().map(convert_table_port).collect())
                    }
                },
            )
        },
    );
}

async fn read_router<T>(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    router: RouterId,
    read: impl FnOnce(&Router) -> T,
) -> Result<Option<T>> {
    Ok(world
        .module::<crate::CoreModule>()
        .networks
        .routers
        .find_router(router)
        .await?
        .map(|router| read(&router)))
}

/// Grey Hack `Router.GetPortVersion`.
async fn port_info(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    router: RouterId,
    lan_ip: &str,
    internal_port: u16,
) -> Result<Option<PortService>> {
    Ok(world
        .module::<crate::CoreModule>()
        .networks
        .routers
        .find_port_service(router, lan_ip, internal_port)
        .await?
        .map(|(service, version)| PortService {
            service: service.name().to_owned(),
            version,
        }))
}

async fn firewall_rules(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    router: RouterId,
) -> Result<Option<Vec<FirewallEntry>>> {
    if world
        .module::<crate::CoreModule>()
        .networks
        .routers
        .find_router(router)
        .await?
        .is_none()
    {
        return Ok(None);
    }

    Ok(Some(
        world
            .module::<crate::CoreModule>()
            .networks
            .router_config
            .list_firewall_rules(router)
            .await?
            .into_iter()
            .map(IntoProtocol::into_protocol)
            .collect(),
    ))
}

/// Reachable computers using it as gateway, then all network routers and switches (`Router.GetComputersIPs`).
async fn devices_lan_ip(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    router: RouterId,
) -> Result<Option<Vec<String>>> {
    let Some(router) = world
        .module::<crate::CoreModule>()
        .networks
        .routers
        .find_router(router)
        .await?
    else {
        return Ok(None);
    };

    Ok(world
        .module::<crate::CoreModule>()
        .networks
        .lan
        .build_lan(router.network)
        .await?
        .map(|lan| lan.collect_router_lan_addresses(&router.local_ip, true)))
}

fn convert_table_port(port: &TablePort) -> Port {
    Port {
        number: port.number,
        internal_port: port.port.number,
        ..convert_port(&port.port, &port.lan_ip)
    }
}
