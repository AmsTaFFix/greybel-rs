use greybel_test_support::future::block_on;
use greybel_test_support::game::headless::Game;

use crate::support::game::{connect_test_client, setup_player};
use crate::support::intrinsics::build_world_from_snapshot;
use crate::support::parity_bank_payments::{
    Observation, observe_game, observe_world, pay, rent_network, set_money,
};

#[tokio::test]
async fn should_match_the_game_when_a_rental_charge_is_paid_and_when_it_is_not() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let address = rent_network(&client, std::process::id() % 10000).await;

    client.disable_network(&address, true).await.unwrap();

    let before_snapshot = client.network_state().await.unwrap();
    let number = before_snapshot.player_bank.as_ref().unwrap().clone();
    let mut world = build_world_from_snapshot(&user, &before_snapshot);

    assert_eq!(
        observe_world(&world, &number, &address),
        observe_game(&before_snapshot)
    );

    pay(&client, &mut world).await;

    let paid_state = observe_game(&client.network_state().await.unwrap());

    assert!(!paid_state.disabled);
    assert_eq!(observe_world(&world, &number, &address), paid_state);

    set_money(&client, &mut world, &number, 10.0).await;
    pay(&client, &mut world).await;

    let unpaid_state = observe_game(&client.network_state().await.unwrap());

    assert!(unpaid_state.disabled);
    assert_eq!(unpaid_state.money, 10.0);
    assert_eq!(observe_world(&world, &number, &address), unpaid_state);
    client.shutdown();
}

#[tokio::test]
async fn should_match_the_game_when_an_admin_charge_cannot_be_paid() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let address = rent_network(&client, std::process::id() % 10000).await;

    client.serve_rental_admin(&address, true).await.unwrap();

    let before_snapshot = client.network_state().await.unwrap();
    let number = before_snapshot.player_bank.as_ref().unwrap().clone();
    let mut world = build_world_from_snapshot(&user, &before_snapshot);
    let hired_state = observe_game(&before_snapshot);

    assert!(hired_state.admin);
    assert_eq!(hired_state.payments.len(), 2);
    assert_eq!(observe_world(&world, &number, &address), hired_state);

    set_money(&client, &mut world, &number, 0.0).await;
    pay(&client, &mut world).await;

    let unpaid_state = observe_game(&client.network_state().await.unwrap());

    assert!(unpaid_state.admin);
    assert!(unpaid_state.disabled);
    assert_eq!(observe_world(&world, &number, &address), unpaid_state);
    client.shutdown();
}

#[tokio::test]
async fn should_match_the_game_when_an_admin_is_hired_and_removed_through_the_bank() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let address = rent_network(&client, std::process::id() % 10000).await;
    let before_snapshot = client.network_state().await.unwrap();
    let number = before_snapshot.player_bank.as_ref().unwrap().clone();
    let mut world = build_world_from_snapshot(&user, &before_snapshot);

    client.serve_rental_admin(&address, false).await.unwrap();
    assert!(
        block_on(world.modules.npcs.jobs.fire_rental_admin(&address))
            .unwrap()
            .unwrap()
            .is_err()
    );
    assert_eq!(
        observe_world(&world, &number, &address),
        observe_game(&client.network_state().await.unwrap())
    );

    client.serve_rental_admin(&address, true).await.unwrap();
    assert!(
        block_on(world.modules.npcs.jobs.hire_rental_admin(&address))
            .unwrap()
            .unwrap()
            .is_ok()
    );

    let hired_state = observe_game(&client.network_state().await.unwrap());

    assert!(hired_state.admin);
    assert_eq!(observe_world(&world, &number, &address), hired_state);

    client.serve_rental_admin(&address, true).await.unwrap();
    assert!(
        block_on(world.modules.npcs.jobs.hire_rental_admin(&address))
            .unwrap()
            .unwrap()
            .is_err()
    );
    assert_eq!(
        observe_world(&world, &number, &address),
        observe_game(&client.network_state().await.unwrap())
    );

    client.serve_rental_admin(&address, false).await.unwrap();
    assert!(
        block_on(world.modules.npcs.jobs.fire_rental_admin(&address))
            .unwrap()
            .unwrap()
            .is_ok()
    );

    let removed_state = observe_game(&client.network_state().await.unwrap());

    assert!(!removed_state.admin);
    assert_eq!(observe_world(&world, &number, &address), removed_state);

    set_money(&client, &mut world, &number, 100.0).await;
    client.serve_rental_admin(&address, true).await.unwrap();
    assert!(
        block_on(world.modules.npcs.jobs.hire_rental_admin(&address))
            .unwrap()
            .unwrap()
            .is_err()
    );

    let refused_state = observe_game(&client.network_state().await.unwrap());

    assert!(!refused_state.admin);
    assert_eq!(refused_state.money, 100.0);
    assert_eq!(observe_world(&world, &number, &address), refused_state);
    client.shutdown();
}

#[tokio::test]
async fn should_match_the_game_when_the_admin_has_no_registered_charge() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let address = rent_network(&client, std::process::id() % 10000).await;

    client.hire_rental_admin(&address).await.unwrap();

    let before_snapshot = client.network_state().await.unwrap();
    let number = before_snapshot.player_bank.as_ref().unwrap().clone();
    let world = build_world_from_snapshot(&user, &before_snapshot);
    let hired_state: Observation = observe_game(&before_snapshot);

    assert!(hired_state.admin);
    assert_eq!(hired_state.payments.len(), 1);
    assert_eq!(observe_world(&world, &number, &address), hired_state);

    client.serve_rental_admin(&address, false).await.unwrap();
    assert!(
        block_on(world.modules.npcs.jobs.fire_rental_admin(&address))
            .unwrap()
            .unwrap()
            .is_err()
    );

    let after_state = observe_game(&client.network_state().await.unwrap());

    assert!(after_state.admin);
    assert_eq!(observe_world(&world, &number, &address), after_state);
    client.shutdown();
}
