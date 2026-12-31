use greyhack_world_programs::protocol::{AdminSeed, AdminSetDate, AdminSnapshot, AdminTick};
use greyhack_world_router::RouteTable;

pub(crate) fn register(routes: &RouteTable) {
    routes.read::<_, _, crate::World, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, crate::World>,
                    _call,
                    _message: AdminSeed| {
            let world = &*ctx.modules;

            Ok(world.handle.world().seed)
        },
    );
    routes.wait::<_, _, crate::World, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, crate::World>,
                    call,
                    message: AdminTick| {
            let cycles = ctx.cycles();
            let program = call.program;
            let target = cycles
                .change(
                    program,
                    true,
                    async move |ctx: &greyhack_world_router::RouteContext<'_, crate::World>,
                                _call| {
                        let world = &*ctx.modules;

                        Ok(world.handle.time_seconds().saturating_add(message.seconds))
                    },
                )
                .await?;
            let budget = cycles.routine_budget();

            while !cycles
                .run_world(async |world| world.advance_step(target, budget).await)
                .await?
            {}

            Ok(cycles
                .run_world(async |world| world.handle.time_seconds())
                .await)
        },
    );
    routes.change::<_, _, crate::World, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, crate::World>,
                    _call,
                    message: AdminSetDate<'static>| {
            let world = &*ctx.modules;

            Ok(world.modules.routines.set_date(&message.date))
        },
    );
    routes.wait::<_, _, crate::World, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, crate::World>,
                    _call,
                    _: AdminSnapshot| { Ok(ctx.cycles().save().await) },
    );
}
