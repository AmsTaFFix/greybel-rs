use greyhack_behaviour::hash_password;
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::CoinId;
use greyhack_world_economy::{Coin, SubWallet};

pub async fn create_bank_world(source_balance: f64, destination_balance: f64) -> World {
    let world = World::new(&PlayerOptions::default()).await.unwrap();

    world
        .modules
        .economy
        .bank
        .add_bank("source", "pw", source_balance)
        .await
        .unwrap();
    world
        .modules
        .economy
        .bank
        .add_bank("destination", "pw", destination_balance)
        .await
        .unwrap();

    world
}

pub async fn find_coin(world: &World, name: &str) -> Coin {
    world
        .modules
        .economy
        .coins
        .coin_by_name(name)
        .await
        .unwrap()
        .expect("the coin")
}

pub async fn add_subwallet(world: &mut World, coin: CoinId, user: &str, balance: f64) {
    world
        .modules
        .economy
        .wallets
        .add_wallet(user, "pw", "0000", "source")
        .await
        .unwrap();
    world
        .modules
        .economy
        .wallets
        .add_subwallet(
            &SubWallet {
                coin,
                user: user.to_owned(),
                password_hash: hash_password("pw"),
                balance,
                info: String::new(),
                wallet_user: user.to_owned(),
            },
            "pw",
        )
        .await
        .unwrap();
}
