use greyhack_world_core::ObjectTableExt as _;
use greyhack_world_router::RouteTable;

use crate::objects::ObjectTableExt;
use crate::routes::protocol::{
    WalletBuyCoin, WalletCancelPendingTrade, WalletGetBalance, WalletGetGlobalOffers,
    WalletGetPendingTrade, WalletGetPin, WalletListCoins, WalletListGlobalCoins,
    WalletResetPassword, WalletSellCoin, WalletShowNodes,
};

mod balances;
mod orders;
use self::balances::{
    list_coins, list_global_coins, read_balance, read_pin, reset_password, show_nodes,
};
use self::orders::{
    buy_coin, cancel_pending_trade, list_global_offers, read_pending_trade, sell_coin,
};

pub(crate) fn register<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    register_wallet_balances::<W>(routes);
    register_wallet_market::<W>(routes);
    register_wallet_credentials::<W>(routes);
}

fn register_wallet_balances<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: WalletListCoins| {
            let world = &*ctx.modules;

            list_coins(world, ctx.trees.objects(call.tree).wallet(message.wallet)?).await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: WalletGetBalance<'static>| {
            let world = &*ctx.modules;

            read_balance(
                world,
                ctx.trees.objects(call.tree).wallet(message.wallet)?,
                &message.coin,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: WalletListGlobalCoins| {
            let world = &*ctx.modules;

            ctx.trees.objects(call.tree).wallet(message.wallet)?;

            list_global_coins(world).await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: WalletShowNodes<'static>| {
            let world = &*ctx.modules;

            show_nodes(
                world,
                ctx.trees.objects(call.tree).wallet(message.wallet)?,
                &message.coin,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: WalletGetPin| {
            let world = &*ctx.modules;

            read_pin(world, ctx.trees.objects(call.tree).wallet(message.wallet)?).await
        },
    );
}

fn register_wallet_market<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: WalletBuyCoin<'static>| {
            let world = &*ctx.modules;

            buy_coin(
                world,
                ctx.trees.objects(call.tree).wallet(message.wallet)?,
                message.amount,
                &message.coin,
                message.price,
                &message.subwallet,
            )
            .await
        },
    );
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: WalletSellCoin<'static>| {
            let world = &*ctx.modules;

            sell_coin(
                world,
                ctx.trees.objects(call.tree).wallet(message.wallet)?,
                message.amount,
                &message.coin,
                message.price,
                &message.subwallet,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: WalletGetPendingTrade<'static>| {
            let world = &*ctx.modules;

            read_pending_trade(
                world,
                ctx.trees.objects(call.tree).wallet(message.wallet)?,
                &message.coin,
            )
            .await
        },
    );
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: WalletCancelPendingTrade<'static>| {
            let world = &*ctx.modules;

            cancel_pending_trade(
                world,
                ctx.trees.objects(call.tree).wallet(message.wallet)?,
                &message.coin,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: WalletGetGlobalOffers<'static>| {
            let world = &*ctx.modules;

            ctx.trees.objects(call.tree).wallet(message.wallet)?;

            list_global_offers(world, &message.coin).await
        },
    );
}

fn register_wallet_credentials<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: WalletResetPassword<'static>| {
            let world = &*ctx.modules;

            reset_password(
                world,
                ctx.trees.objects(call.tree).wallet(message.wallet)?,
                ctx.trees
                    .objects(call.tree)
                    .session(
                        ctx.session(call)
                            .expect("dispatch checked the active program"),
                    )?
                    .computer,
                &message.password,
            )
            .await
        },
    );
}
