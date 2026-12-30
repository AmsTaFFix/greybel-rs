use greyhack_behaviour::verify_password;
use greyhack_world_core::ObjectTableExt as _;
use greyhack_world_router::RouteTable;

use crate::objects::{ObjectTableExt, SubWalletRef};
use crate::routes::protocol::{
    EconomyFailure, Failure, Figure, IntoProtocol as _, Outcome, ScriptFailure,
    SubWalletCheckPassword, SubWalletDeleteSubwallet, SubWalletGetBalance, SubWalletGetInfo,
    SubWalletGetUser, SubWalletLastTransaction, SubWalletMining, SubWalletSetInfo,
    SubWalletWalletUsername, Transaction,
};
use crate::routes::{OperationError, Result};
use crate::{MineJobFailure, MineJobState, SubWallet};

pub(crate) fn register<
    W: greyhack_world_router::WorldContext<
            Computer = greyhack_world_core::ComputerId,
            Error = greyhack_world_core::WorldError,
        > + 'static,
>(
    routes: &RouteTable,
) {
    register_sub_wallet_accounts::<W>(routes);
    register_sub_wallet_details::<W>(routes);
    register_sub_wallet_miner::<W>(routes);
}

fn register_sub_wallet_accounts<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: SubWalletGetBalance| {
            let world = &*ctx.modules;

            read_balance(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .sub_wallet(message.sub_wallet)?,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: SubWalletGetUser| {
            Ok(Some(
                ctx.trees
                    .objects(call.tree)
                    .sub_wallet(message.sub_wallet)?
                    .user
                    .clone(),
            ))
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: SubWalletCheckPassword<'static>| {
            let world = &*ctx.modules;

            check_password(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .sub_wallet(message.sub_wallet)?,
                &message.password,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: SubWalletGetInfo| {
            let world = &*ctx.modules;

            read_info(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .sub_wallet(message.sub_wallet)?,
            )
            .await
        },
    );
}

fn register_sub_wallet_details<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: SubWalletSetInfo<'static>| {
            let world = &*ctx.modules;

            set_info(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .sub_wallet(message.sub_wallet)?,
                &message.info,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: SubWalletWalletUsername| {
            let world = &*ctx.modules;

            read_wallet_username(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .sub_wallet(message.sub_wallet)?,
            )
            .await
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: SubWalletLastTransaction| {
            let world = &*ctx.modules;

            read_last_transaction(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .sub_wallet(message.sub_wallet)?,
            )
            .await
        },
    );
}

fn register_sub_wallet_miner<
    W: greyhack_world_router::WorldContext<
            Computer = greyhack_world_core::ComputerId,
            Error = greyhack_world_core::WorldError,
        > + 'static,
>(
    routes: &RouteTable,
) {
    routes.wait::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: SubWalletMining| {
            let cycles = ctx.cycles();
            let program = call.program;
            let start = cycles
                .change(
                    program,
                    true,
                    async move |ctx: &greyhack_world_router::RouteContext<'_, W>, call| {
                        let world = &*ctx.modules;

                        if ctx
                            .trees
                            .get_mut(call.tree)
                            .expect("the indexed tree exists")
                            .state::<MineJobState>()
                            .work
                            .is_some()
                        {
                            return Ok(Err(MineJobFailure::SecondMineJob));
                        }

                        let session = ctx
                            .trees
                            .get_mut(call.tree)
                            .expect("the indexed tree exists")
                            .session(program)
                            .expect("dispatch checked the active program");
                        let sub_wallet = &ctx
                            .trees
                            .objects(call.tree)
                            .sub_wallet(message.sub_wallet)?;
                        let start = world
                            .module::<crate::EconomyModule>()
                            .mine_jobs
                            .schedule_mine_on(
                                sub_wallet.coin,
                                &sub_wallet.user,
                                ctx.trees.objects(call.tree).session(session)?.computer,
                            )
                            .await?;

                        Ok::<_, OperationError>(start.inspect(|&job| {
                            ctx.trees
                                .get_mut(call.tree)
                                .expect("the indexed tree exists")
                                .state_mut::<MineJobState>()
                                .work = Some(job);
                        }))
                    },
                )
                .await?;

            let end = match start {
                Ok(work) => cycles
                    .defer::<Result<(), MineJobFailure>>(program, work)
                    .await
                    .ok_or_else(|| OperationError::Script(ScriptFailure::ProgramEnded))?,
                Err(failure) => return Ok(create_mine_job_outcome(failure)),
            };

            match end {
                Ok(()) => Ok(Outcome::True),
                Err(failure) => Ok(create_mine_job_outcome(failure)),
            }
        },
    );
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: SubWalletDeleteSubwallet| {
            let world = &*ctx.modules;

            delete(
                world,
                &ctx.trees
                    .objects(call.tree)
                    .sub_wallet(message.sub_wallet)?,
            )
            .await
        },
    );
}

async fn read_sub_wallet_value<T>(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    sub_wallet: &SubWalletRef,
    read: impl FnOnce(&SubWallet) -> T,
) -> Result<Option<T>> {
    Ok(world
        .module::<crate::EconomyModule>()
        .wallets
        .subwallet(sub_wallet.coin, &sub_wallet.user)
        .await?
        .map(|sub_wallet| read(&sub_wallet)))
}

async fn update_sub_wallet<T>(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    sub_wallet: &SubWalletRef,
    change: impl FnOnce(&mut SubWallet) -> T,
) -> Result<Option<T>> {
    let Some(mut row) = world
        .module::<crate::EconomyModule>()
        .wallets
        .subwallet(sub_wallet.coin, &sub_wallet.user)
        .await?
    else {
        return Ok(None);
    };
    let result = change(&mut row);

    world
        .module::<crate::EconomyModule>()
        .wallets
        .save_subwallet(&row)
        .await?;

    Ok(Some(result))
}

pub async fn read_balance(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    sub_wallet: &SubWalletRef,
) -> Result<Figure> {
    Ok(read_sub_wallet_value(world, sub_wallet, |sub| sub.balance)
        .await?
        .map_or(
            Figure::Failure(Failure::Economy(EconomyFailure::UnknownSubwallet)),
            Figure::Number,
        ))
}

pub async fn read_info(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    sub_wallet: &SubWalletRef,
) -> Result<Option<String>> {
    read_sub_wallet_value(world, sub_wallet, |sub| sub.info.clone()).await
}

pub async fn read_wallet_username(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    sub_wallet: &SubWalletRef,
) -> Result<Option<String>> {
    read_sub_wallet_value(world, sub_wallet, |sub| sub.wallet_user.clone()).await
}

pub async fn check_password(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    sub_wallet: &SubWalletRef,
    password: &str,
) -> Result<Option<bool>> {
    read_sub_wallet_value(world, sub_wallet, |sub| {
        verify_password(&sub.password_hash, password)
    })
    .await
}

pub async fn read_last_transaction(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    sub_wallet: &SubWalletRef,
) -> Result<Option<Transaction>> {
    Ok(world
        .module::<crate::EconomyModule>()
        .wallets
        .last_transaction(sub_wallet.coin, &sub_wallet.user)
        .await?
        .map(|last| Transaction {
            dest_account: last.dest_account,
            amount: last.amount,
            direction: last.direction,
            date: last.date,
        }))
}

pub async fn set_info(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    sub_wallet: &SubWalletRef,
    info: &str,
) -> Result<Option<bool>> {
    Ok(
        update_sub_wallet(world, sub_wallet, |sub| info.clone_into(&mut sub.info))
            .await?
            .map(|()| true),
    )
}

fn create_mine_job_outcome(failure: MineJobFailure) -> Outcome {
    Outcome::Failure(Failure::Economy(EconomyFailure::MineJob(
        failure.into_protocol(),
    )))
}

pub async fn delete(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    sub_wallet: &SubWalletRef,
) -> Result<bool> {
    Ok(world
        .module::<crate::EconomyModule>()
        .mine_jobs
        .delete_subwallet(sub_wallet.coin, &sub_wallet.user)
        .await?)
}
