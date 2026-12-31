use greyhack_behaviour::{NetworkKind, SubscriptionKind};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::NetworkId;
use greyhack_world_creation::NetworkOptions;
use greyhack_world_economy::BankSubscription;

pub const FIRST_IP: &str = "45.45.45.46";
pub const SECOND_IP: &str = "45.45.45.47";
pub const POOR: &str = "poor";
pub const THIRTY_TWO_DAYS: u64 = 32 * 86_400;

pub async fn create_world() -> World {
    let world = World::new(&PlayerOptions::default()).await.unwrap();

    world
        .modules
        .economy
        .bank
        .add_bank(POOR, "pw", 10.0)
        .await
        .unwrap();

    world
}

pub async fn create_rent_server_network(world: &mut World, public_ip: &str) -> NetworkId {
    let router = world
        .modules
        .creation
        .network_generation
        .add_network(&NetworkOptions {
            public_ip: Some(public_ip.to_owned()),
            ..NetworkOptions::default()
        })
        .await
        .unwrap();
    let network = world
        .modules
        .core
        .networks
        .routers
        .find_router(router)
        .await
        .unwrap()
        .unwrap()
        .network;

    world
        .modules
        .core
        .networks
        .settings
        .set_network_kind(network, NetworkKind::RentServer)
        .await
        .unwrap();

    network
}

pub async fn rent(world: &mut World, bank: &str, network: NetworkId, public_ip: &str) -> i64 {
    let price = world
        .modules
        .economy
        .bank
        .rental_price(network)
        .await
        .unwrap();

    assert!(
        world
            .modules
            .economy
            .bank
            .add_subscription(bank, SubscriptionKind::Rented, price, public_ip)
            .await
            .unwrap()
    );

    price
}

pub async fn is_disabled(world: &World, network: NetworkId) -> bool {
    world
        .modules
        .core
        .networks
        .settings
        .find_network(network)
        .await
        .unwrap()
        .unwrap()
        .inactive
}

pub async fn bank_balance(world: &World, bank: &str) -> f64 {
    world
        .modules
        .economy
        .bank
        .bank_account(bank)
        .await
        .unwrap()
        .unwrap()
        .money
}

pub async fn subscription(
    world: &World,
    bank: &str,
    kind: SubscriptionKind,
) -> Option<BankSubscription> {
    world
        .modules
        .economy
        .bank
        .bank_subscription(bank, kind)
        .await
        .unwrap()
}

pub fn payments_of(routines: &[&'static str]) -> Vec<&'static str> {
    routines
        .iter()
        .copied()
        .filter(|key| *key == "economy.payment")
        .collect()
}

pub async fn payment_dates(world: &World) -> Vec<u64> {
    world
        .modules
        .routines
        .scheduled_routines()
        .await
        .unwrap()
        .into_iter()
        .filter(|entry| entry.key == "economy.payment")
        .map(|entry| entry.at)
        .collect()
}
