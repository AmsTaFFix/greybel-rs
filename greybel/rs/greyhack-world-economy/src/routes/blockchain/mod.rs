use greyhack_world_core::{Access, ComputerId, ObjectTableExt as _};
use greyhack_world_router::RouteTable;

use crate::objects::{CoinRef, ObjectTableExt};
use crate::routes::Result;
use crate::routes::protocol::{
    BlockchainAmountMined, BlockchainCoinPrice, BlockchainCreateWallet, BlockchainDeleteCoin,
    BlockchainGetCoin, BlockchainGetCoinName, BlockchainLoginWallet, BlockchainShowHistory,
    CoinLogin, EconomyFailure, Failure, WalletLogin,
};
use crate::{Connectivity, WalletId};

mod coins;
mod logins;
use self::coins::{read_coin_price, read_mined_amount, show_history};
use self::logins::{create_wallet, delete_coin, login_coin, login_wallet, resolve_coin_name};

pub(crate) fn register<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    register_blockchain_prices::<W>(routes);
    register_blockchain_access::<W>(routes);
    register_blockchain_lifecycle::<W>(routes);
}

fn register_blockchain_prices<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: BlockchainCoinPrice<'static>| {
            let world = &*ctx.modules;

            read_coin_price(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .blockchain(message.blockchain)?,
                &ctx.terminal_computers(call),
                &message.coin,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: BlockchainShowHistory<'static>| {
            let world = &*ctx.modules;

            show_history(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .blockchain(message.blockchain)?,
                &ctx.terminal_computers(call),
                &message.coin,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: BlockchainAmountMined<'static>| {
            let world = &*ctx.modules;

            read_mined_amount(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .blockchain(message.blockchain)?,
                &ctx.terminal_computers(call),
                &message.coin,
            )
            .await
        },
    );
}

fn register_blockchain_access<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: BlockchainGetCoin<'static>| {
            let world = &*ctx.modules;
            let access = &ctx
                .trees
                .objects(call.tree)
                .blockchain(message.blockchain)?;
            let computer = access.computer;
            let login = login_coin(
                world,
                access,
                &ctx.terminal_computers(call),
                message.user.as_deref(),
                message.password.as_deref(),
                message.coin.as_deref(),
            )
            .await?;

            Ok(match login {
                Login::Null => CoinLogin::Null,
                Login::Object(coin) => CoinLogin::Coin(
                    ctx.trees
                        .objects(call.tree)
                        .add_coin(CoinRef { coin, computer }),
                ),
                Login::Failure(failure) => CoinLogin::Failure(failure),
            })
        },
    );
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: BlockchainCreateWallet<'static>| {
            let world = &*ctx.modules;
            let login = create_wallet(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .blockchain(message.blockchain)?,
                ctx.trees
                    .objects(call.tree)
                    .session(
                        ctx.session(call)
                            .expect("dispatch checked the active program"),
                    )?
                    .computer,
                &ctx.terminal_computers(call),
                message.user.as_deref(),
                message.password.as_deref(),
            )
            .await?;

            Ok(add_wallet_login(&mut ctx.trees.objects(call.tree), login))
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: BlockchainLoginWallet<'static>| {
            let world = &*ctx.modules;
            let login = login_wallet(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .blockchain(message.blockchain)?,
                &ctx.terminal_computers(call),
                message.user.as_deref(),
                message.password.as_deref(),
            )
            .await?;

            Ok(add_wallet_login(&mut ctx.trees.objects(call.tree), login))
        },
    );
}

fn register_blockchain_lifecycle<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: BlockchainDeleteCoin<'static>| {
            let world = &*ctx.modules;

            delete_coin(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .blockchain(message.blockchain)?,
                &ctx.terminal_computers(call),
                message.coin.as_deref(),
                message.user.as_deref(),
                message.password.as_deref(),
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: BlockchainGetCoinName<'static>| {
            let world = &*ctx.modules;

            resolve_coin_name(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .blockchain(message.blockchain)?,
                &ctx.terminal_computers(call),
                &ctx.trees
                    .objects(call.tree)
                    .session(
                        ctx.session(call)
                            .expect("dispatch checked the active program"),
                    )?
                    .user,
                message.user.as_deref(),
                message.password.as_deref(),
            )
            .await
        },
    );
}

fn add_wallet_login(
    objects: &mut greyhack_world_programs::ObjectTableHandle<ComputerId>,
    login: Login<WalletId>,
) -> WalletLogin {
    match login {
        Login::Null => WalletLogin::Null,
        Login::Object(wallet) => WalletLogin::Wallet(objects.add_wallet(wallet)),
        Login::Failure(failure) => WalletLogin::Failure(failure),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Login<T> {
    Null,
    Object(T),
    Failure(Failure),
}

pub(super) async fn require_online(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    blockchain: &Access,
    terminal_computers: &[ComputerId],
) -> Result<Result<(), Failure>> {
    if world
        .module::<crate::EconomyModule>()
        .coins
        .connectivity(blockchain.computer, terminal_computers)
        .await?
        == Connectivity::Online
    {
        Ok(Ok(()))
    } else {
        Ok(Err(Failure::Economy(EconomyFailure::NoInternet)))
    }
}
