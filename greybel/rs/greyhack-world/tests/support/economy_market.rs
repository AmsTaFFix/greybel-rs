use greyhack_behaviour::{Side, hash_password};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_economy::{Offer, SubWallet, WalletId};

pub async fn create_market_world() -> (World, WalletId, WalletId) {
    let world = World::new(&PlayerOptions::default()).await.unwrap();

    world
        .modules
        .economy
        .bank
        .add_bank("seller-bank", "pw", 0.0)
        .await
        .unwrap();
    world
        .modules
        .economy
        .bank
        .add_bank("buyer-bank", "pw", 100_000.0)
        .await
        .unwrap();

    let seller = world
        .modules
        .economy
        .wallets
        .add_wallet("seller", "pw", "0000", "seller-bank")
        .await
        .unwrap();
    let buyer = world
        .modules
        .economy
        .wallets
        .add_wallet("buyer", "pw", "0000", "buyer-bank")
        .await
        .unwrap();

    let coin = world
        .modules
        .economy
        .coins
        .coin_id("Bitcoin")
        .await
        .unwrap()
        .unwrap();

    for (wallet, user, amount) in [(seller, "seller-sub", 40.0), (buyer, "buyer-sub", 0.0)] {
        world
            .modules
            .economy
            .wallets
            .add_subwallet(
                &SubWallet {
                    coin,
                    user: user.to_owned(),
                    password_hash: hash_password("pw"),
                    balance: amount,
                    info: String::new(),
                    wallet_user: world
                        .modules
                        .economy
                        .wallets
                        .wallet(wallet)
                        .await
                        .unwrap()
                        .unwrap()
                        .user,
                },
                "pw",
            )
            .await
            .unwrap();
        world
            .modules
            .economy
            .wallets
            .add_balance(wallet, "Bitcoin", amount)
            .await
            .unwrap();
    }

    (world, seller, buyer)
}

pub async fn balance(world: &World, wallet: WalletId, coin: &str) -> Option<f64> {
    world
        .modules
        .economy
        .wallets
        .balance(wallet, coin)
        .await
        .unwrap()
}

pub async fn bank_balance(world: &World, number: &str) -> f64 {
    world
        .modules
        .economy
        .bank
        .bank_account(number)
        .await
        .unwrap()
        .expect("the bank account")
        .money
}

pub async fn offers(world: &World, name: &str, side: Side) -> Vec<Offer> {
    let coin = world
        .modules
        .economy
        .coins
        .coin_by_name(name)
        .await
        .unwrap()
        .expect("the coin");

    world
        .modules
        .economy
        .market
        .offers(coin.id, side)
        .await
        .unwrap()
}
