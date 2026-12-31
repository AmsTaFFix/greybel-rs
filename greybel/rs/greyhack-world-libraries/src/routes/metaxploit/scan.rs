use greyhack_world_router::{Call, RouteContext};

use crate::objects::MetaLibRef;
use crate::routes::protocol::{IntoProtocol, LibraryScan, PrintLine, ScriptFailure, ZoneScan};
use crate::routes::{OperationError, Result};

pub(super) async fn scan<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
>(
    ctx: &RouteContext<'_, W>,
    call: Call,
    meta_lib: &MetaLibRef,
    version: &str,
) -> Result<Option<LibraryScan>> {
    let Some(library) =
        crate::routes::meta_lib::read_library(&*ctx.modules, meta_lib, Clone::clone).await?
    else {
        return Ok(None);
    };

    Ok(ctx
        .modules
        .module::<crate::LibraryModule>()
        .metaxploit
        .scan_library(&library, version)
        .await?
        .map(|scan| {
            if scan.hidden_zones {
                ctx.print(call, PrintLine::HiddenZonesWarning);
            }

            LibraryScan {
                addresses: scan.addresses,
            }
        }))
}

pub(super) async fn scan_address_without_metaxploit(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    meta_lib: &MetaLibRef,
    address: &str,
) -> Result<Option<ZoneScan>> {
    let requires_metaxploit = crate::routes::meta_lib::read_library(world, meta_lib, |library| {
        library.has_weaknesses_at(address)
    })
    .await?;

    if requires_metaxploit == Some(true) {
        return Err(OperationError::Script(ScriptFailure::GameCrash));
    }

    scan_address(world, meta_lib, "", address).await
}

pub(super) async fn scan_address(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    meta_lib: &MetaLibRef,
    version: &str,
    address: &str,
) -> Result<Option<ZoneScan>> {
    Ok(
        crate::routes::meta_lib::read_library(world, meta_lib, |library| {
            library.scan_zone(version, address)
        })
        .await?
        .map(|scan| ZoneScan {
            zone_exists: scan.zone_exists,
            weaknesses: scan
                .weaknesses
                .iter()
                .map(IntoProtocol::into_protocol)
                .collect(),
        }),
    )
}
