use greyhack_world_core::{Access, ComputerId};

use super::require_online;
use crate::Coin;
use crate::routes::Result;
use crate::routes::protocol::{CoinPrice, EconomyFailure, Failure, Figure, PriceHistory};

pub(super) async fn read_coin_figure(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    blockchain: &Access,
    terminal_computers: &[ComputerId],
    name: &str,
    read: impl AsyncFnOnce(&Coin) -> Result<f64>,
) -> Result<Figure> {
    if let Err(failure) = require_online(world, blockchain, terminal_computers).await? {
        return Ok(Figure::Failure(failure));
    }

    let Some(coin) = world
        .module::<crate::EconomyModule>()
        .coins
        .coin_by_name(name)
        .await?
    else {
        return Ok(Figure::Failure(Failure::Economy(
            EconomyFailure::UnknownCoin(name.to_owned()),
        )));
    };

    Ok(Figure::Number(read(&coin).await?))
}

pub(super) async fn read_coin_price(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    blockchain: &Access,
    terminal_computers: &[ComputerId],
    name: &str,
) -> Result<Figure> {
    read_coin_figure(world, blockchain, terminal_computers, name, async |coin| {
        Ok(world
            .module::<crate::EconomyModule>()
            .market
            .visible_price(coin.id)
            .await?
            .unwrap_or(coin.price))
    })
    .await
}

pub(super) async fn read_mined_amount(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    blockchain: &Access,
    terminal_computers: &[ComputerId],
    name: &str,
) -> Result<Figure> {
    read_coin_figure(world, blockchain, terminal_computers, name, async |coin| {
        Ok(coin.mined_coins)
    })
    .await
}

pub(super) async fn show_history(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    blockchain: &Access,
    terminal_computers: &[ComputerId],
    name: &str,
) -> Result<PriceHistory> {
    if let Err(failure) = require_online(world, blockchain, terminal_computers).await? {
        return Ok(PriceHistory::Failure(failure));
    }

    let Some(coin) = world
        .module::<crate::EconomyModule>()
        .coins
        .coin_by_name(name)
        .await?
    else {
        return Ok(PriceHistory::Null);
    };

    Ok(PriceHistory::Prices(
        world
            .module::<crate::EconomyModule>()
            .market
            .price_history(coin.id)
            .await?
            .into_iter()
            .map(|record| CoinPrice {
                price: record.price,
                date: record.date,
            })
            .collect(),
    ))
}
