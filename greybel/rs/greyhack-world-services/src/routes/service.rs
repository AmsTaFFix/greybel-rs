use greyhack_world_programs::protocol::{
    Failure, Outcome, ServiceControlFailure, ServiceInstallService, ServiceStartService,
    ServiceStopService,
};
use greyhack_world_router::RouteTable;

use crate::objects::ObjectTableExt;
use crate::routes::protocol::IntoProtocol as _;
use crate::{ServiceControlFailure as WorldFailure, ServiceStart};

pub(crate) fn register<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: ServiceInstallService| {
            let world = &*ctx.modules;
            let service = &ctx.trees.objects(call.tree).service(message.service)?;

            Ok(
                match world
                    .module::<crate::ServicesModule>()
                    .control
                    .control_install_service(
                        service.access.computer,
                        &service.access.user,
                        service.service,
                    )
                    .await?
                {
                    Ok(is_success) => is_success.into_protocol(),
                    Err(failure) => to_refusal(failure),
                },
            )
        },
    );
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: ServiceStartService| {
            let world = &*ctx.modules;
            let service = &ctx.trees.objects(call.tree).service(message.service)?;

            Ok(
                match world
                    .module::<crate::ServicesModule>()
                    .control
                    .control_start_service(
                        service.access.computer,
                        &service.access.user,
                        service.service,
                    )
                    .await?
                {
                    Ok(ServiceStart::MissingService) => Outcome::False,
                    Ok(ServiceStart::Success) => Outcome::True,
                    Ok(ServiceStart::Failure) => Outcome::Null,
                    Err(failure) => to_refusal(failure),
                },
            )
        },
    );
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: ServiceStopService| {
            let world = &*ctx.modules;
            let service = &ctx.trees.objects(call.tree).service(message.service)?;

            Ok(
                match world
                    .module::<crate::ServicesModule>()
                    .control
                    .control_stop_service(
                        service.access.computer,
                        &service.access.user,
                        service.service,
                    )
                    .await?
                {
                    Ok(is_success) => is_success.into_protocol(),
                    Err(failure) => to_refusal(failure),
                },
            )
        },
    );
}

fn to_refusal(failure: WorldFailure) -> Outcome {
    Outcome::Failure(Failure::ServiceControl(match failure {
        WorldFailure::NonRootUser => ServiceControlFailure::RootOnly,
        WorldFailure::RouterHttp => ServiceControlFailure::RouterHttp,
    }))
}
