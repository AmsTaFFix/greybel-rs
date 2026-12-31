use greybel_test_support::future::block_on;
use greyhack_behaviour::{SubscriptionKind, parse_date};
use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::NetworkSnapshot;
use greyhack_world::World;

use super::game::join_network;

pub const PAYMENT_INTERVAL_SECONDS: u64 = 32 * 86_400;

pub const RENTAL_AMOUNT: i64 = 150;

#[derive(Debug, PartialEq)]
pub struct Observation {
    pub money: f64,
    pub disabled: bool,
    pub admin: bool,
    pub payments: Vec<(&'static str, i64, u64, Vec<String>)>,
}

fn find_player_account(snapshot: &NetworkSnapshot) -> (String, f64) {
    let number = snapshot
        .player_bank
        .as_ref()
        .expect("the player's bank account")
        .clone();
    let money = snapshot
        .banks
        .iter()
        .find(|bank| bank.number == number)
        .map(|bank| bank.money)
        .expect("the player's bank account is read");

    (number, money)
}

pub fn observe_game(snapshot: &NetworkSnapshot) -> Observation {
    let (number, money) = find_player_account(snapshot);

    Observation {
        money,
        disabled: snapshot.is_disabled,
        admin: snapshot.rental_admin,
        payments: snapshot
            .subscriptions
            .iter()
            .filter(|payment| payment.bank == number)
            .map(|payment| {
                (
                    match payment.kind.as_ref() {
                        "BANK" => "Bank",
                        "RENTED" => "Rented",
                        "ADMIN" => "Admin",
                        other => panic!("the game's payment kind {other}"),
                    },
                    payment.amount,
                    parse_date(&payment.next_date),
                    payment.public_ips.iter().map(ToString::to_string).collect(),
                )
            })
            .collect(),
    }
}

pub fn observe_world(world: &World, number: &str, public_ip: &str) -> Observation {
    let router = block_on(
        world
            .modules
            .core
            .networks
            .routers
            .find_router_at(public_ip),
    )
    .expect("the router is read")
    .expect("the rented network");
    let network = block_on(
        world
            .modules
            .core
            .networks
            .settings
            .find_network(router.network),
    )
    .expect("the network is read")
    .expect("the rented network");
    let payments =
        block_on(world.modules.economy.bank.bank_subscriptions()).expect("the payments are read");

    Observation {
        money: block_on(world.modules.economy.bank.bank_account(number))
            .expect("the account is read")
            .expect("the player's account")
            .money,
        disabled: network.inactive,
        admin: block_on(world.modules.npcs.jobs.has_super_admin(router.network))
            .expect("the admin is read"),
        payments: payments
            .into_iter()
            .filter(|payment| payment.bank == number)
            .map(|payment| {
                (
                    match payment.kind {
                        SubscriptionKind::Bank => "Bank",
                        SubscriptionKind::Rented => "Rented",
                        SubscriptionKind::Admin => "Admin",
                    },
                    payment.amount,
                    payment.next_payment_at,
                    payment.public_ips,
                )
            })
            .collect(),
    }
}

pub async fn rent_network(client: &TestClient, suffix: u32) -> String {
    client
        .setup_blockchain(&format!("Bp{suffix}"), &format!("b{suffix}"))
        .await
        .expect("the player's bank account");

    let network = client
        .spawn_network("RentServer")
        .await
        .expect("a rented server");
    let address = network.public_ip.clone();

    join_network(client, &address).await;
    client
        .rent_network(&address, RENTAL_AMOUNT, false)
        .await
        .expect("the player rents the network");

    address
}

pub async fn pay(client: &TestClient, world: &mut World) {
    client
        .advance_clock(PAYMENT_INTERVAL_SECONDS)
        .await
        .expect("the game clock moves");
    client
        .run_payments()
        .await
        .expect("the game's payments run");
    world
        .modules
        .routines
        .advance_clock(PAYMENT_INTERVAL_SECONDS);
    block_on(world.modules.economy.bank.run_subscription_payments())
        .expect("the world's payments run");
}

pub async fn set_money(client: &TestClient, world: &mut World, number: &str, money: f64) {
    client
        .set_player_money(money)
        .await
        .expect("the game's money is set");

    let current_balance = block_on(world.modules.economy.bank.bank_account(number))
        .expect("the account is read")
        .expect("the player's account")
        .money;

    block_on(
        world
            .modules
            .economy
            .bank
            .deposit(number, money - current_balance),
    )
    .expect("the world's money is set");
}
