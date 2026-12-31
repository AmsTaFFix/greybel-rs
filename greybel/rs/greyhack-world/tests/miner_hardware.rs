use greyhack_world::{PlayerOptions, World};
use greyhack_world_core::MinerHardware;
use greyhack_world_creation::ComputerOptions;

use crate::support::{create_subwallet, read_computer, save_copy};

#[tokio::test]
async fn should_choose_a_miner_with_power_and_keep_other_computers_pending() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let router = read_computer(&world, world.handle.player())
        .await
        .router
        .unwrap();
    let weak_miner = world
        .modules
        .creation
        .network_generation
        .add_computer_to(
            router,
            &ComputerOptions {
                miner_hardware: MinerHardware {
                    cpu_speed: 0.0,
                    cpu_cores: 0,
                    ram_model: 0,
                    gpu_hashrate: 0.0,
                },
                ..ComputerOptions::default()
            },
        )
        .await
        .unwrap()
        .unwrap();
    let powerful_miner = world
        .modules
        .creation
        .network_generation
        .add_computer_to(router, &ComputerOptions::default())
        .await
        .unwrap()
        .unwrap();
    let coin = world
        .modules
        .economy
        .coins
        .coin_by_name("Ether")
        .await
        .unwrap()
        .unwrap();
    let wallet = world
        .modules
        .economy
        .wallets
        .add_wallet("alice", "pw", "pin", "test")
        .await
        .unwrap();

    let mut account = create_subwallet(coin.id, "alice", 0.0);

    account.password_hash = greyhack_behaviour::hash_password("");
    world
        .modules
        .economy
        .wallets
        .add_subwallet(&account, "")
        .await
        .unwrap();
    world
        .modules
        .economy
        .mine_jobs
        .schedule_mine_on(coin.id, "alice", weak_miner)
        .await
        .unwrap()
        .unwrap();
    world
        .modules
        .economy
        .mine_jobs
        .schedule_mine_on(coin.id, "alice", powerful_miner)
        .await
        .unwrap()
        .unwrap();

    world.tick(0).await.unwrap();

    assert_eq!(
        world
            .modules
            .economy
            .wallets
            .subwallet(coin.id, "alice")
            .await
            .unwrap()
            .unwrap()
            .balance,
        coin.reward
    );
    assert_eq!(
        world
            .modules
            .economy
            .mine_jobs
            .count_active_nodes(wallet, coin.id)
            .await
            .unwrap(),
        1
    );
    world.tick(60).await.unwrap();
    assert_eq!(
        world
            .modules
            .economy
            .mine_jobs
            .count_active_nodes(wallet, coin.id)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        world
            .modules
            .economy
            .wallets
            .subwallet(coin.id, "alice")
            .await
            .unwrap()
            .unwrap()
            .balance,
        coin.reward
    );
}

#[tokio::test]
async fn should_compute_the_csharp_hardware_weight() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let router = read_computer(&world, world.handle.player())
        .await
        .router
        .unwrap();
    let machine = world
        .modules
        .creation
        .network_generation
        .add_computer_to(
            router,
            &ComputerOptions {
                miner_hardware: MinerHardware {
                    cpu_speed: 2.0,
                    cpu_cores: 4,
                    ram_model: 3,
                    gpu_hashrate: 5.0,
                },
                ..ComputerOptions::default()
            },
        )
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        world
            .modules
            .core
            .computers
            .hardware
            .read_hardware(machine)
            .await
            .unwrap()
            .mining_power(),
        1.2 + 3.072 + 5.0
    );
}

#[tokio::test]
async fn should_preserve_mining_hardware() {
    let mut world = World::new(&PlayerOptions::default()).await.unwrap();
    let router = read_computer(&world, world.handle.player())
        .await
        .router
        .unwrap();
    let machine = world
        .modules
        .creation
        .network_generation
        .add_computer_to(
            router,
            &ComputerOptions {
                miner_hardware: MinerHardware {
                    cpu_speed: 2.5,
                    cpu_cores: 8,
                    ram_model: 4,
                    gpu_hashrate: 12.0,
                },
                ..ComputerOptions::default()
            },
        )
        .await
        .unwrap()
        .unwrap();

    let database = save_copy(&mut world).await;
    let restored_world = World::load(&database).await.unwrap();
    let hardware = restored_world
        .modules
        .core
        .computers
        .hardware
        .read_hardware(machine)
        .await
        .unwrap();

    assert_eq!(hardware.cpus[0].speed, 2.5);
    assert_eq!(hardware.cpus[0].cores, 8);
    assert_eq!(hardware.rams[0].model, 4);
    assert_eq!(hardware.gpus[0].hashrate, 12.0);
}
