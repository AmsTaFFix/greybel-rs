use greyhack_world_core::ComputerId;

use crate::WalletId;
use crate::routes::Result;
use crate::routes::protocol::{EconomyFailure, Failure, Figure, IntoProtocol as _, Outcome};

pub(super) async fn list_coins(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    wallet: WalletId,
) -> Result<Vec<String>> {
    if world
        .module::<crate::EconomyModule>()
        .wallets
        .wallet(wallet)
        .await?
        .is_none()
    {
        return Ok(Vec::new());
    }

    Ok(world
        .module::<crate::EconomyModule>()
        .wallets
        .balances(wallet)
        .await?
        .into_iter()
        .map(|(name, _)| name)
        .collect())
}

pub(super) async fn read_balance(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    wallet: WalletId,
    coin: &str,
) -> Result<Figure> {
    if world
        .module::<crate::EconomyModule>()
        .wallets
        .wallet(wallet)
        .await?
        .is_none()
    {
        return Ok(Figure::Null);
    }

    if coin.is_empty() {
        return Ok(Figure::Number(
            world
                .module::<crate::EconomyModule>()
                .wallets
                .total_balance(wallet)
                .await?,
        ));
    }

    Ok(world
        .module::<crate::EconomyModule>()
        .wallets
        .balance(wallet, coin)
        .await?
        .map_or(
            Figure::Failure(Failure::Economy(EconomyFailure::NoCoinBalance)),
            Figure::Number,
        ))
}

pub(super) async fn list_global_coins(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
) -> Result<Vec<String>> {
    Ok(world
        .module::<crate::EconomyModule>()
        .coins
        .coins()
        .await?
        .into_iter()
        .map(|coin| coin.name)
        .collect())
}

pub(super) async fn show_nodes(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    wallet: WalletId,
    coin: &str,
) -> Result<Figure> {
    if world
        .module::<crate::EconomyModule>()
        .wallets
        .wallet(wallet)
        .await?
        .is_none()
    {
        return Ok(Figure::Failure(Failure::Economy(
            EconomyFailure::UnknownWallet,
        )));
    }

    let Some(coin) = world
        .module::<crate::EconomyModule>()
        .coins
        .coin_id(coin)
        .await?
    else {
        return Ok(Figure::Failure(Failure::Economy(
            EconomyFailure::UnknownCoin(coin.to_owned()),
        )));
    };

    Ok(Figure::Number(f64::from(
        u32::try_from(
            world
                .module::<crate::EconomyModule>()
                .mine_jobs
                .count_active_nodes(wallet, coin)
                .await?,
        )
        .unwrap_or(u32::MAX),
    )))
}

pub(super) async fn read_pin(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    wallet: WalletId,
) -> Result<Option<String>> {
    Ok(world
        .module::<crate::EconomyModule>()
        .wallets
        .wallet(wallet)
        .await?
        .map(|wallet| wallet.pin))
}

pub(super) async fn reset_password(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    wallet: WalletId,
    host: ComputerId,
    password: &str,
) -> Result<Outcome> {
    Ok(
        match world
            .module::<crate::EconomyModule>()
            .wallets
            .reset_wallet_password(wallet, host, password)
            .await?
        {
            Ok(()) => Outcome::True,
            Err(failure) => Outcome::Failure(failure.into_protocol()),
        },
    )
}
