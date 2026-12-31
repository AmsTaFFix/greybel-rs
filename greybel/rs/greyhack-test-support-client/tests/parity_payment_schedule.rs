use greybel_test_support::future::block_on;
use greybel_test_support::game::headless::Game;

use crate::support::game::{connect_test_client, setup_player};
use crate::support::intrinsics::build_world_from_snapshot;
use crate::support::parity_bank_payments::{observe_game, observe_world, rent_network};
use crate::support::parity_payment_schedule::TEN_DAYS;

#[tokio::test]
async fn should_match_the_game_when_the_payments_fall_due_one_after_the_other() {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let address = rent_network(&client, std::process::id() % 10000).await;

    client.set_player_money(10_000.0).await.unwrap();
    client.advance_clock(TEN_DAYS).await.unwrap();
    client.serve_rental_admin(&address, true).await.unwrap();

    let before_snapshot = client.network_state().await.unwrap();
    let number = before_snapshot.player_bank.as_ref().unwrap().clone();
    let world = build_world_from_snapshot(&user, &before_snapshot);
    let hired_state = observe_game(&before_snapshot);

    assert_eq!(hired_state.payments.len(), 2);
    assert_eq!(observe_world(&world, &number, &address), hired_state);

    let rental_date = hired_state
        .payments
        .iter()
        .find(|payment| payment.0 == "Rented")
        .map(|payment| payment.2)
        .expect("the rental charge");
    let admin_date = hired_state
        .payments
        .iter()
        .find(|payment| payment.0 == "Admin")
        .map(|payment| payment.2)
        .expect("the admin charge");

    assert!(rental_date < admin_date);

    let wait_seconds = rental_date - world.handle.time_seconds();

    client.advance_clock(wait_seconds).await.unwrap();
    client.run_payment("RENTED").await.unwrap();
    block_on(world.tick(wait_seconds)).expect("the clock moves");

    let first_observation = observe_game(&client.network_state().await.unwrap());

    assert_eq!(observe_world(&world, &number, &address), first_observation);

    let wait_seconds = admin_date - world.handle.time_seconds();

    client.advance_clock(wait_seconds).await.unwrap();
    client.run_payment("ADMIN").await.unwrap();
    block_on(world.tick(wait_seconds)).expect("the clock moves");

    let second_observation = observe_game(&client.network_state().await.unwrap());

    assert_eq!(observe_world(&world, &number, &address), second_observation);
    client.shutdown();
}
