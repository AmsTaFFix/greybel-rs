use greyhack_world_core::{Access, CoinId, ComputerId};

use super::{Login, require_online};
use crate::WalletId;
use crate::routes::Result;
use crate::routes::protocol::{CoinName, EconomyFailure, Failure, IntoProtocol as _, Outcome};

pub(super) async fn login_coin(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    blockchain: &Access,
    terminal_computers: &[ComputerId],
    user: Option<&str>,
    password: Option<&str>,
    name: Option<&str>,
) -> Result<Login<CoinId>> {
    if let Err(failure) = require_online(world, blockchain, terminal_computers).await? {
        return Ok(Login::Failure(failure));
    }

    let (Some(user), Some(password), Some(name)) = (user, password, name) else {
        return Ok(Login::Null);
    };

    Ok(world
        .module::<crate::EconomyModule>()
        .coins
        .login_coin(name, user, password)
        .await?
        .map_or(
            Login::Failure(Failure::Economy(EconomyFailure::IncorrectCredentials)),
            Login::Object,
        ))
}

pub(super) async fn login_wallet(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    blockchain: &Access,
    terminal_computers: &[ComputerId],
    user: Option<&str>,
    password: Option<&str>,
) -> Result<Login<WalletId>> {
    if let Err(failure) = require_online(world, blockchain, terminal_computers).await? {
        return Ok(Login::Failure(failure));
    }

    let (Some(user), Some(password)) = (user, password) else {
        return Ok(Login::Null);
    };

    Ok(world
        .module::<crate::EconomyModule>()
        .wallets
        .login_wallet(user, password)
        .await?
        .map_or(
            Login::Failure(Failure::Economy(EconomyFailure::IncorrectCredentials)),
            Login::Object,
        ))
}

pub(super) async fn create_wallet(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    blockchain: &Access,
    host: ComputerId,
    terminal_computers: &[ComputerId],
    user: Option<&str>,
    password: Option<&str>,
) -> Result<Login<WalletId>> {
    if let Err(failure) = require_online(world, blockchain, terminal_computers).await? {
        return Ok(Login::Failure(failure));
    }

    let (Some(user), Some(password)) = (user, password) else {
        return Ok(Login::Null);
    };

    Ok(
        match world
            .module::<crate::EconomyModule>()
            .wallets
            .create_wallet_for(host, user, password)
            .await?
        {
            Ok(id) => Login::Object(id),
            Err(failure) => Login::Failure(failure.into_protocol()),
        },
    )
}

pub(super) async fn delete_coin(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    blockchain: &Access,
    terminal_computers: &[ComputerId],
    name: Option<&str>,
    user: Option<&str>,
    password: Option<&str>,
) -> Result<Outcome> {
    if let Err(failure) = require_online(world, blockchain, terminal_computers).await? {
        return Ok(Outcome::Failure(failure));
    }

    let (Some(name), Some(user), Some(password)) = (name, user, password) else {
        return Ok(Outcome::Null);
    };

    Ok(
        match world
            .module::<crate::EconomyModule>()
            .coins
            .delete_coin_as_creator(name, user, password)
            .await?
        {
            Ok(()) => Outcome::True,
            Err(failure) => Outcome::Failure(failure.into_protocol()),
        },
    )
}

pub(super) async fn resolve_coin_name(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    blockchain: &Access,
    terminal_computers: &[ComputerId],
    session_user: &str,
    user: Option<&str>,
    password: Option<&str>,
) -> Result<CoinName> {
    if let Err(failure) = require_online(world, blockchain, terminal_computers).await? {
        return Ok(CoinName::Failure(failure));
    }

    let (Some(user), Some(password)) = (user, password) else {
        return Ok(CoinName::Null);
    };

    Ok(
        match world
            .module::<crate::EconomyModule>()
            .coins
            .resolve_creator_coin_name(session_user, user, password)
            .await?
        {
            Ok(name) => CoinName::Name(name),
            Err(failure) => CoinName::Failure(failure.into_protocol()),
        },
    )
}
