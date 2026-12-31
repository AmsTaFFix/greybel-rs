use greyhack_behaviour::{LibraryKind, is_valid_version};
use greyhack_world_core::ComputerId;

use crate::routes::Result;
use crate::routes::protocol::{
    AdminBuyExploit, ExploitListing, ExploitOffer, Failure, IntoProtocol as _, Outcome,
};
use crate::{ExploitPurchase, ExploitShopFailure};

pub(super) async fn list_exploit_offers(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    library: &str,
    version: &str,
) -> Result<ExploitListing> {
    let result = match LibraryKind::from_file_name(library) {
        Some(kind) => {
            world
                .module::<crate::LibraryModule>()
                .shop
                .exploit_offers(kind, version)
                .await?
        }
        None if is_valid_version(version) => Err(ExploitShopFailure::NoResults),
        None => Err(ExploitShopFailure::InvalidVersion),
    };

    Ok(match result {
        Ok(offers) => ExploitListing::Offers(
            offers
                .into_iter()
                .map(|offer| ExploitOffer {
                    name: offer.name,
                    description: offer.description,
                    price: offer.price,
                })
                .collect(),
        ),
        Err(failure) => ExploitListing::Failure(Failure::Shop(failure.into_protocol())),
    })
}

pub(super) async fn buy_exploit(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    computer: ComputerId,
    user: &str,
    terminal_computers: &[ComputerId],
    message: &AdminBuyExploit<'_>,
) -> Result<Outcome> {
    let Some(library) = LibraryKind::from_file_name(&message.library) else {
        return Ok(Outcome::Failure(Failure::Shop(
            ExploitShopFailure::UnknownExploit.into_protocol(),
        )));
    };
    let sale = world
        .module::<crate::LibraryModule>()
        .shop
        .buy_exploit(
            computer,
            user,
            terminal_computers,
            &ExploitPurchase {
                library,
                version: &message.version,
                exploit: &message.exploit,
                folder: &message.folder,
                compile: message.compile,
            },
        )
        .await?;

    Ok(sale.map_or_else(
        |failure| Outcome::Failure(Failure::Shop(failure.into_protocol())),
        |_| Outcome::True,
    ))
}
