use greybel_test_support::future::block_on;
pub use greybel_test_support::world::create_subwallet;
use greyhack_behaviour::hash_password;
use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::CoinId;
use greyhack_world_economy::SubWallet;

pub fn find_ether(world: &World) -> CoinId {
    block_on(world.modules.economy.coins.coin_by_name("Ether"))
        .expect("the world reads")
        .expect("Ether")
        .id
}

pub fn add_subwallet(world: &mut World, subwallet: &SubWallet) {
    block_on(async {
        if world
            .modules
            .economy
            .wallets
            .wallet_by_user(&subwallet.wallet_user)
            .await
            .expect("the world reads")
            .is_none()
        {
            world
                .modules
                .economy
                .wallets
                .add_wallet(&subwallet.wallet_user, "test", "0000", "test")
                .await
                .expect("the wallet is added");
        }

        let mut subwallet = subwallet.clone();

        subwallet.password_hash = hash_password("");
        world
            .modules
            .economy
            .wallets
            .add_subwallet(&subwallet, "")
            .await
            .expect("the subwallet is added");
    });
}

pub fn create_test_owned_ether_world() -> World {
    let world = block_on(World::new(&PlayerOptions::default())).expect("a world");
    let coin = find_ether(&world);
    let mut target = block_on(world.modules.economy.coins.coin(coin))
        .expect("the world reads")
        .expect("Ether");

    "test".clone_into(&mut target.creator_user);
    target.creator_password_hash = hash_password("test");
    block_on(world.modules.economy.coins.save_coin(&target)).expect("the coin is saved");

    world
}

pub fn parse_minutes(date: &str) -> u32 {
    let number = |range: std::ops::Range<usize>| date[range].parse::<u32>().expect("a number");

    (number(0..2) * 24 + number(14..16)) * 60 + number(17..19)
}
