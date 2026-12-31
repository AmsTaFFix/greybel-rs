use greyhack_behaviour::ServiceId;
use greyhack_world_programs::protocol::{
    AdminFailure, AdminInstallSmartphoneAdb, AdminServiceRecords, AdminUpdateServiceRecord,
    Failure, Outcome,
};
use greyhack_world_router::RouteTable;

use crate::routes::Result;
use crate::{Record, RecordFailure};

pub(crate) fn register<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    _call,
                    message: AdminServiceRecords<'static>| {
            read_service_records(&*ctx.modules, &message).await
        },
    );
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    _call,
                    message: AdminUpdateServiceRecord<'static>| {
            update_service_record(&*ctx.modules, &message).await
        },
    );
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    _call,
                    message: AdminInstallSmartphoneAdb<'static>| {
            let world = &*ctx.modules;
            let Some(computer) = world
                .module::<greyhack_world_core::CoreModule>()
                .networks
                .routers
                .find_computer_at(&message.public_ip, &message.lan_ip)
                .await?
            else {
                return Ok(false);
            };

            Ok(world
                .module::<crate::ServicesModule>()
                .installer
                .install_smartphone_adb(computer)
                .await?)
        },
    );
}

async fn read_service_records(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    message: &AdminServiceRecords<'_>,
) -> Result<Option<String>> {
    let Some(computer) = world
        .module::<greyhack_world_core::CoreModule>()
        .networks
        .routers
        .find_computer_at(&message.public_ip, &message.lan_ip)
        .await?
    else {
        return Ok(None);
    };
    let Some(service) = ServiceId::from_name(&message.service) else {
        return Ok(None);
    };

    Ok(world
        .module::<crate::ServicesModule>()
        .installer
        .read_service_records(computer, service)
        .await?
        .map(|records| records.to_json()))
}

async fn update_service_record(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    message: &AdminUpdateServiceRecord<'_>,
) -> Result<Outcome> {
    let to_failure = |admin_failure| Ok(Outcome::Failure(Failure::Admin(admin_failure)));
    let Some(computer) = world
        .module::<greyhack_world_core::CoreModule>()
        .networks
        .routers
        .find_computer_at(&message.public_ip, &message.lan_ip)
        .await?
    else {
        return to_failure(AdminFailure::MissingRecord);
    };
    let Some(service) = ServiceId::from_name(&message.service) else {
        return to_failure(AdminFailure::CorruptedRecords);
    };
    let Some(record) = Record::parse_service_record(service, &message.record) else {
        return to_failure(AdminFailure::CorruptedRecords);
    };

    match world
        .module::<crate::ServicesModule>()
        .installer
        .update_service_record(computer, service, record)
        .await?
    {
        Ok(()) => Ok(Outcome::True),
        Err(RecordFailure::UnreadableRecords) => to_failure(AdminFailure::CorruptedRecords),
        Err(RecordFailure::MissingEntry) => to_failure(AdminFailure::MissingRecord),
    }
}
