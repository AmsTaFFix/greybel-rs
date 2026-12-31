use greyhack_world_core::{CoinId, ComputerId};

use crate::objects::{CoinRef, ObjectTableExt};
use crate::routes::protocol::{
    EconomyFailure, Failure, IntoProtocol as _, ObjectId, Outcome, ScriptFailure,
};
use crate::routes::{OperationError, Result};
use crate::{Coin, Connectivity, EconomyFailure as WorldFailure};

pub(super) async fn require_online_coin(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    objects: &greyhack_world_programs::ObjectTableHandle<ComputerId>,
    terminal_computers: &[ComputerId],
    id: ObjectId,
) -> Result<CoinId> {
    let CoinRef { coin, computer } = objects.coin(id)?;

    match world
        .module::<crate::EconomyModule>()
        .coins
        .connectivity(computer, terminal_computers)
        .await?
    {
        Connectivity::Online => Ok(coin),
        Connectivity::Missing => Err(create_refusal(EconomyFailure::ComputerUnavailable)),
        Connectivity::Offline => Err(create_refusal(EconomyFailure::NoInternet)),
    }
}

pub(super) async fn read_coin_value<T>(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    coin: CoinId,
    read: impl FnOnce(&Coin) -> T,
) -> Result<Option<T>> {
    Ok(world
        .module::<crate::EconomyModule>()
        .coins
        .coin(coin)
        .await?
        .map(|coin| read(&coin)))
}

pub(super) fn map_setting_result(
    result: std::result::Result<bool, WorldFailure>,
) -> Result<Option<bool>> {
    match result {
        Ok(true) => Ok(Some(true)),
        Ok(false) => Ok(None),
        Err(failure) => Err(create_world_refusal(failure)),
    }
}

pub(super) fn create_refusal(failure: EconomyFailure) -> OperationError {
    OperationError::Script(ScriptFailure::Refused(Failure::Economy(failure)))
}

pub(super) fn create_world_refusal(failure: WorldFailure) -> OperationError {
    OperationError::Script(ScriptFailure::Refused(failure.into_protocol()))
}

pub(super) async fn transfer(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    coin: CoinId,
    origin: &str,
    destination: &str,
    amount: i64,
) -> Result<Outcome> {
    let date = world
        .module::<greyhack_world_core::CoreModule>()
        .world
        .clone()
        .date();

    Ok(
        match world
            .module::<crate::EconomyModule>()
            .wallets
            .transfer(coin, origin, destination, amount, &date)
            .await?
        {
            Ok(()) => Outcome::True,
            Err(failure) => Outcome::Failure(Failure::Economy(EconomyFailure::Transfer(
                failure.into_protocol(),
            ))),
        },
    )
}
