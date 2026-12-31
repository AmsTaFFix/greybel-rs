use greyhack_behaviour::{RENTAL_ADMIN_PRICE, SubscriptionKind, add_month};
use greyhack_world::{World, WorldDatabase};
use greyhack_world_core::Database;
use greyhack_world_economy::PurchaseFailure;
use greyhack_world_npcs::RentalAdminFailure;

use crate::support::bank_payments::{
    FIRST_IP, POOR, SECOND_IP, THIRTY_TWO_DAYS, bank_balance, create_rent_server_network,
    create_world, is_disabled, payment_dates, payments_of, rent, subscription,
};

#[tokio::test]
#[expect(
    clippy::cast_precision_loss,
    reason = "The expected balance uses the game's f64 money representation"
)]
async fn should_enable_the_rented_networks_when_their_charge_is_paid() {
    let mut world = create_world().await;
    let network = create_rent_server_network(&mut world, FIRST_IP).await;
    let price = rent(&mut world, "test", network, FIRST_IP).await;
    let start_time = world.handle.time_seconds();

    world
        .modules
        .core
        .networks
        .settings
        .disable_network(FIRST_IP, true)
        .await
        .unwrap();
    world.modules.routines.advance_clock(THIRTY_TWO_DAYS);
    world
        .modules
        .economy
        .bank
        .run_subscription_payments()
        .await
        .unwrap();

    let paid_account = world
        .modules
        .economy
        .bank
        .bank_account("test")
        .await
        .unwrap()
        .unwrap();
    let rental = subscription(&world, "test", SubscriptionKind::Rented)
        .await
        .unwrap();

    assert!(!is_disabled(&world, network).await);
    assert_eq!(paid_account.money, 3000.0 - price as f64);
    assert_eq!(paid_account.transactions.len(), 1);
    assert_eq!(paid_account.transactions[0].amount, -price);
    assert_eq!(paid_account.transactions[0].reason, "Monthly Payment");
    assert!(paid_account.transactions[0].success);
    assert_eq!(rental.next_payment_at, add_month(add_month(start_time)));
    assert_eq!(rental.public_ips, [FIRST_IP]);
}

#[tokio::test]
async fn should_disable_the_rented_networks_when_their_charge_cannot_be_paid() {
    let mut world = create_world().await;
    let first_network = create_rent_server_network(&mut world, FIRST_IP).await;
    let second_network = create_rent_server_network(&mut world, SECOND_IP).await;

    rent(&mut world, POOR, first_network, FIRST_IP).await;
    world
        .modules
        .economy
        .bank
        .add_subscription(POOR, SubscriptionKind::Rented, 40, SECOND_IP)
        .await
        .unwrap();
    world.modules.routines.advance_clock(THIRTY_TWO_DAYS);
    world
        .modules
        .economy
        .bank
        .run_subscription_payments()
        .await
        .unwrap();

    let poor_account = world
        .modules
        .economy
        .bank
        .bank_account(POOR)
        .await
        .unwrap()
        .unwrap();

    assert!(is_disabled(&world, first_network).await);
    assert!(is_disabled(&world, second_network).await);
    assert_eq!(poor_account.money, 10.0);
    assert_eq!(poor_account.transactions.len(), 1);
    assert!(!poor_account.transactions[0].success);
    assert_eq!(
        subscription(&world, POOR, SubscriptionKind::Rented)
            .await
            .unwrap()
            .public_ips,
        [FIRST_IP, SECOND_IP]
    );
}

#[tokio::test]
async fn should_keep_the_admin_when_the_admin_charge_cannot_be_paid() {
    let mut world = create_world().await;
    let network = create_rent_server_network(&mut world, FIRST_IP).await;

    world
        .modules
        .npcs
        .jobs
        .hire_rental_admin(FIRST_IP)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let admin = subscription(&world, "test", SubscriptionKind::Admin)
        .await
        .unwrap();

    assert_eq!(admin.amount, RENTAL_ADMIN_PRICE);
    assert!(admin.public_ips.is_empty());

    world
        .modules
        .economy
        .bank
        .deposit("test", -(bank_balance(&world, "test").await))
        .await
        .unwrap();
    world.modules.routines.advance_clock(THIRTY_TWO_DAYS);
    world
        .modules
        .economy
        .bank
        .run_subscription_payments()
        .await
        .unwrap();

    let bank = world
        .modules
        .economy
        .bank
        .bank_account("test")
        .await
        .unwrap()
        .unwrap();

    assert!(!bank.transactions.last().unwrap().success);
    assert!(!is_disabled(&world, network).await);
    assert!(
        world
            .modules
            .npcs
            .jobs
            .has_super_admin(network)
            .await
            .unwrap()
    );
    assert!(
        subscription(&world, "test", SubscriptionKind::Admin)
            .await
            .is_some()
    );
}

#[tokio::test]
async fn should_not_change_networks_for_bank_fees() {
    let mut world = create_world().await;
    let network = create_rent_server_network(&mut world, FIRST_IP).await;

    world
        .modules
        .economy
        .bank
        .add_subscription(POOR, SubscriptionKind::Bank, 50, "")
        .await
        .unwrap();
    world
        .modules
        .core
        .networks
        .settings
        .disable_network(FIRST_IP, true)
        .await
        .unwrap();
    world.modules.routines.advance_clock(THIRTY_TWO_DAYS);
    world
        .modules
        .economy
        .bank
        .run_subscription_payments()
        .await
        .unwrap();

    assert!(is_disabled(&world, network).await);

    world
        .modules
        .core
        .networks
        .settings
        .disable_network(FIRST_IP, false)
        .await
        .unwrap();
    world.modules.routines.advance_clock(THIRTY_TWO_DAYS);
    world
        .modules
        .economy
        .bank
        .run_subscription_payments()
        .await
        .unwrap();

    assert!(!is_disabled(&world, network).await);
}

#[tokio::test]
async fn should_list_a_network_once_and_drop_a_subscription_that_cancels() {
    let world = create_world().await;
    let kind = SubscriptionKind::Rented;

    world
        .modules
        .economy
        .bank
        .add_subscription("test", kind, 50, FIRST_IP)
        .await
        .unwrap();
    world
        .modules
        .economy
        .bank
        .add_subscription("test", kind, 25, FIRST_IP)
        .await
        .unwrap();
    world
        .modules
        .economy
        .bank
        .add_subscription("test", kind, 5, "")
        .await
        .unwrap();
    world
        .modules
        .economy
        .bank
        .add_subscription("test", kind, 10, SECOND_IP)
        .await
        .unwrap();

    let rental = subscription(&world, "test", kind).await.unwrap();

    assert_eq!(rental.amount, 90);
    assert_eq!(rental.public_ips, [FIRST_IP, SECOND_IP]);

    world
        .modules
        .economy
        .bank
        .add_subscription("test", kind, -90, "")
        .await
        .unwrap();

    assert!(subscription(&world, "test", kind).await.is_none());
    assert!(
        !world
            .modules
            .economy
            .bank
            .add_subscription("unknown", kind, 5, "")
            .await
            .unwrap()
    );

    world
        .modules
        .economy
        .bank
        .add_subscription("test", kind, -5, "")
        .await
        .unwrap();

    assert_eq!(subscription(&world, "test", kind).await.unwrap().amount, -5);
}

#[tokio::test]
async fn should_remove_an_admins_charge_and_the_subscription_once_it_is_spent() {
    let world = create_world().await;
    let kind = SubscriptionKind::Admin;

    assert!(
        !world
            .modules
            .economy
            .bank
            .remove_admin_payment("test")
            .await
            .unwrap()
    );

    world
        .modules
        .economy
        .bank
        .add_subscription("test", kind, 2 * RENTAL_ADMIN_PRICE, "")
        .await
        .unwrap();

    assert!(
        world
            .modules
            .economy
            .bank
            .remove_admin_payment("test")
            .await
            .unwrap()
    );
    assert_eq!(
        subscription(&world, "test", kind).await.unwrap().amount,
        RENTAL_ADMIN_PRICE
    );
    assert!(
        world
            .modules
            .economy
            .bank
            .remove_admin_payment("test")
            .await
            .unwrap()
    );
    assert!(subscription(&world, "test", kind).await.is_none());
    assert!(
        !world
            .modules
            .economy
            .bank
            .remove_admin_payment("test")
            .await
            .unwrap()
    );

    world
        .modules
        .economy
        .bank
        .add_subscription("test", kind, 100, "")
        .await
        .unwrap();
    assert!(
        world
            .modules
            .economy
            .bank
            .remove_admin_payment("test")
            .await
            .unwrap()
    );
    assert!(subscription(&world, "test", kind).await.is_none());
}

#[tokio::test]
async fn should_take_a_deleted_rented_network_off_the_subscriptions() {
    let mut world = create_world().await;
    let first_network = create_rent_server_network(&mut world, FIRST_IP).await;
    let second_network = create_rent_server_network(&mut world, SECOND_IP).await;
    let first_price = rent(&mut world, "test", first_network, FIRST_IP).await;
    let second_price = rent(&mut world, "test", second_network, SECOND_IP).await;

    world
        .modules
        .npcs
        .jobs
        .hire_rental_admin(FIRST_IP)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    assert_eq!(
        world
            .modules
            .economy
            .bank
            .rental_price(first_network)
            .await
            .unwrap(),
        first_price + RENTAL_ADMIN_PRICE
    );
    assert_eq!(
        subscription(&world, "test", SubscriptionKind::Rented)
            .await
            .unwrap()
            .amount,
        first_price + second_price
    );

    assert!(
        world
            .modules
            .economy
            .bank
            .remove_network(FIRST_IP)
            .await
            .unwrap()
    );

    let rental = subscription(&world, "test", SubscriptionKind::Rented)
        .await
        .unwrap();

    assert_eq!(rental.amount, second_price);
    assert_eq!(rental.public_ips, [SECOND_IP]);
    assert!(
        subscription(&world, "test", SubscriptionKind::Admin)
            .await
            .is_none()
    );
    assert!(
        world
            .modules
            .core
            .networks
            .routers
            .find_router_at(FIRST_IP)
            .await
            .unwrap()
            .is_none()
    );

    assert!(
        world
            .modules
            .economy
            .bank
            .remove_network(SECOND_IP)
            .await
            .unwrap()
    );
    assert!(
        subscription(&world, "test", SubscriptionKind::Rented)
            .await
            .is_none()
    );
}

#[tokio::test]
async fn should_keep_the_network_when_the_admin_subscription_is_missing() {
    let mut world = create_world().await;
    let network = create_rent_server_network(&mut world, FIRST_IP).await;
    let price = rent(&mut world, "test", network, FIRST_IP).await;

    world
        .modules
        .npcs
        .jobs
        .hire_rental_admin(FIRST_IP)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(
        world
            .modules
            .economy
            .bank
            .remove_admin_payment("test")
            .await
            .unwrap()
    );
    assert_eq!(
        subscription(&world, "test", SubscriptionKind::Rented)
            .await
            .unwrap()
            .amount,
        price
    );
    assert!(
        !world
            .modules
            .economy
            .bank
            .remove_network(FIRST_IP)
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .core
            .networks
            .routers
            .find_router_at(FIRST_IP)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        subscription(&world, "test", SubscriptionKind::Rented)
            .await
            .is_none()
    );
}

#[tokio::test]
async fn should_delete_a_network_nobody_rents_without_touching_subscriptions() {
    let mut world = create_world().await;
    let rented_network = create_rent_server_network(&mut world, FIRST_IP).await;
    let other_network = create_rent_server_network(&mut world, SECOND_IP).await;
    let price = rent(&mut world, "test", rented_network, FIRST_IP).await;

    assert!(
        world
            .modules
            .economy
            .bank
            .remove_network(SECOND_IP)
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .core
            .networks
            .settings
            .find_network(other_network)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        subscription(&world, "test", SubscriptionKind::Rented)
            .await
            .unwrap()
            .amount,
        price
    );
}

#[tokio::test]
async fn should_move_the_rental_charge_with_the_speed_pack() {
    let mut world = create_world().await;
    let network = create_rent_server_network(&mut world, FIRST_IP).await;
    let other_network = create_rent_server_network(&mut world, SECOND_IP).await;
    let price = rent(&mut world, "test", network, FIRST_IP).await;

    world
        .modules
        .economy
        .bank
        .set_net_speed(FIRST_IP, 25)
        .await
        .unwrap();

    // Pack M costs 25 and pack XXL 170.
    assert_eq!(
        subscription(&world, "test", SubscriptionKind::Rented)
            .await
            .unwrap()
            .amount,
        price + 145
    );
    assert_eq!(
        world
            .modules
            .economy
            .bank
            .rental_price(network)
            .await
            .unwrap(),
        price + 145
    );

    world
        .modules
        .economy
        .bank
        .set_net_speed(FIRST_IP, 3)
        .await
        .unwrap();

    assert_eq!(
        subscription(&world, "test", SubscriptionKind::Rented)
            .await
            .unwrap()
            .amount,
        price - 15
    );

    world
        .modules
        .economy
        .bank
        .set_net_speed(SECOND_IP, 25)
        .await
        .unwrap();

    assert_eq!(
        subscription(&world, "test", SubscriptionKind::Rented)
            .await
            .unwrap()
            .amount,
        price - 15
    );
    assert_eq!(
        world
            .modules
            .core
            .networks
            .settings
            .find_network(other_network)
            .await
            .unwrap()
            .unwrap()
            .net_speed,
        25
    );
}

#[tokio::test]
#[expect(
    clippy::cast_precision_loss,
    reason = "The expected balance uses the game's f64 money representation"
)]
async fn should_charge_the_player_for_an_admin_and_register_the_monthly_charge() {
    let mut world = create_world().await;
    let network = create_rent_server_network(&mut world, FIRST_IP).await;
    let coupons = world
        .modules
        .libraries
        .shop
        .coupons(world.handle.player())
        .await
        .unwrap();
    let price = world
        .modules
        .economy
        .bank
        .rental_price(network)
        .await
        .unwrap();

    world
        .modules
        .npcs
        .jobs
        .hire_rental_admin(FIRST_IP)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let bank = world
        .modules
        .economy
        .bank
        .bank_account("test")
        .await
        .unwrap()
        .unwrap();
    let admin = subscription(&world, "test", SubscriptionKind::Admin)
        .await
        .unwrap();

    assert_eq!(bank.money, 3000.0 - RENTAL_ADMIN_PRICE as f64);
    assert_eq!(
        bank.transactions.last().unwrap().reason,
        "Hire admin services"
    );
    assert_eq!(
        bank.transactions.last().unwrap().amount,
        -RENTAL_ADMIN_PRICE
    );
    assert_eq!(
        world
            .modules
            .libraries
            .shop
            .coupons(world.handle.player())
            .await
            .unwrap(),
        coupons
    );
    assert_eq!(admin.amount, RENTAL_ADMIN_PRICE);
    assert_eq!(
        admin.next_payment_at,
        add_month(world.handle.time_seconds())
    );
    assert_eq!(
        world
            .modules
            .economy
            .bank
            .rental_price(network)
            .await
            .unwrap(),
        price + RENTAL_ADMIN_PRICE
    );

    world
        .modules
        .npcs
        .jobs
        .fire_rental_admin(FIRST_IP)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    assert!(
        subscription(&world, "test", SubscriptionKind::Admin)
            .await
            .is_none()
    );
    assert!(
        !world
            .modules
            .npcs
            .jobs
            .has_super_admin(network)
            .await
            .unwrap()
    );
    assert_eq!(
        world
            .modules
            .npcs
            .jobs
            .fire_rental_admin(FIRST_IP)
            .await
            .unwrap(),
        Some(Err(RentalAdminFailure::NoAdmin))
    );
}

#[tokio::test]
async fn should_not_hire_an_admin_the_player_cannot_pay() {
    let mut world = create_world().await;
    let network = create_rent_server_network(&mut world, FIRST_IP).await;
    let other_network = create_rent_server_network(&mut world, SECOND_IP).await;

    world
        .modules
        .npcs
        .jobs
        .hire_rental_admin(FIRST_IP)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let refused_hire = world
        .modules
        .npcs
        .jobs
        .hire_rental_admin(SECOND_IP)
        .await
        .unwrap();

    assert_eq!(
        refused_hire,
        Some(Err(RentalAdminFailure::Purchase(
            PurchaseFailure::InsufficientFunds
        )))
    );
    assert!(
        !world
            .modules
            .npcs
            .jobs
            .has_super_admin(other_network)
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .npcs
            .jobs
            .has_super_admin(network)
            .await
            .unwrap()
    );
    assert_eq!(
        subscription(&world, "test", SubscriptionKind::Admin)
            .await
            .unwrap()
            .amount,
        RENTAL_ADMIN_PRICE
    );
    assert_eq!(bank_balance(&world, "test").await, 500.0);
}

#[tokio::test]
async fn should_not_fire_an_admin_without_a_registered_charge() {
    let mut world = create_world().await;
    let network = create_rent_server_network(&mut world, FIRST_IP).await;

    world
        .modules
        .npcs
        .jobs
        .hire_rental_admin(FIRST_IP)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    world
        .modules
        .economy
        .bank
        .remove_admin_payment("test")
        .await
        .unwrap();

    assert_eq!(
        world
            .modules
            .npcs
            .jobs
            .fire_rental_admin(FIRST_IP)
            .await
            .unwrap(),
        Some(Err(RentalAdminFailure::NoAdminPayment))
    );
    assert!(
        world
            .modules
            .npcs
            .jobs
            .has_super_admin(network)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn should_not_hire_an_admin_without_a_bank_account() {
    let mut world = World::new(&greyhack_world::PlayerOptions {
        bank_number: None,
        ..greyhack_world::PlayerOptions::default()
    })
    .await
    .unwrap();

    create_rent_server_network(&mut world, FIRST_IP).await;

    assert_eq!(
        world
            .modules
            .npcs
            .jobs
            .hire_rental_admin(FIRST_IP)
            .await
            .unwrap(),
        Some(Err(RentalAdminFailure::Purchase(
            PurchaseFailure::NoBankAccount
        )))
    );
}

#[tokio::test]
async fn should_keep_the_listed_networks_when_the_world_is_saved_and_loaded() {
    let mut world = create_world().await;
    let first_network = create_rent_server_network(&mut world, FIRST_IP).await;
    let second_network = create_rent_server_network(&mut world, SECOND_IP).await;

    rent(&mut world, "test", first_network, FIRST_IP).await;
    rent(&mut world, "test", second_network, SECOND_IP).await;

    let database = Database::open_in_memory().await.unwrap();

    world.save_into(&database).await.unwrap();

    let loaded_world = World::load(&database).await.unwrap();

    assert_eq!(
        loaded_world
            .modules
            .economy
            .bank
            .bank_subscriptions()
            .await
            .unwrap(),
        world
            .modules
            .economy
            .bank
            .bank_subscriptions()
            .await
            .unwrap()
    );
    assert_eq!(
        subscription(&loaded_world, "test", SubscriptionKind::Rented)
            .await
            .unwrap()
            .public_ips,
        [FIRST_IP, SECOND_IP]
    );
}

#[tokio::test]
#[expect(
    clippy::cast_precision_loss,
    reason = "The expected balance uses the game's f64 money representation"
)]
async fn should_run_each_payment_at_its_own_date() {
    let mut world = create_world().await;
    let network = create_rent_server_network(&mut world, FIRST_IP).await;
    let price = rent(&mut world, "test", network, FIRST_IP).await;
    let start_time = world.handle.time_seconds();

    world.tick(10 * 86_400).await.unwrap();
    world
        .modules
        .economy
        .bank
        .add_subscription("test", SubscriptionKind::Admin, 100, "")
        .await
        .unwrap();

    let admin_due_date = add_month(world.handle.time_seconds());
    let report = world
        .tick(add_month(start_time) - world.handle.time_seconds())
        .await
        .unwrap();
    let rental = subscription(&world, "test", SubscriptionKind::Rented)
        .await
        .unwrap();
    let admin = subscription(&world, "test", SubscriptionKind::Admin)
        .await
        .unwrap();
    let paid_account = world
        .modules
        .economy
        .bank
        .bank_account("test")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(payments_of(&report.routines).len(), 1);
    assert_eq!(payments_of(&report.routines)[0], "economy.payment");
    assert_eq!(paid_account.money, 3000.0 - price as f64);
    assert_eq!(paid_account.transactions.len(), 1);
    assert_eq!(rental.next_payment_at, add_month(add_month(start_time)));
    assert_eq!(admin.next_payment_at, admin_due_date);
    assert_eq!(
        payment_dates(&world).await,
        [admin_due_date, rental.next_payment_at]
    );

    world
        .tick(admin_due_date - world.handle.time_seconds())
        .await
        .unwrap();

    let paid_account = world
        .modules
        .economy
        .bank
        .bank_account("test")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(paid_account.money, 3000.0 - price as f64 - 100.0);
    assert_eq!(paid_account.transactions.len(), 2);
}

#[tokio::test]
async fn should_not_run_a_payment_that_was_removed() {
    let mut world = create_world().await;
    let network = create_rent_server_network(&mut world, FIRST_IP).await;
    let price = rent(&mut world, "test", network, FIRST_IP).await;

    assert!(
        world
            .modules
            .economy
            .bank
            .remove_rental_payments("test", FIRST_IP, price, false)
            .await
            .unwrap()
    );
    assert!(payment_dates(&world).await.is_empty());

    world.modules.routines.advance_clock(THIRTY_TWO_DAYS);

    let report = world.tick(0).await.unwrap();

    assert!(payments_of(&report.routines).is_empty());
    assert_eq!(bank_balance(&world, "test").await, 3000.0);
}

#[tokio::test]
async fn should_move_a_missed_payment_a_month_on_when_payments_are_restored() {
    let mut world = create_world().await;
    let network = create_rent_server_network(&mut world, FIRST_IP).await;

    rent(&mut world, "test", network, FIRST_IP).await;
    world.modules.routines.advance_clock(2 * THIRTY_TWO_DAYS);
    world.modules.economy.bank.restore_payments().await.unwrap();

    let rental = subscription(&world, "test", SubscriptionKind::Rented)
        .await
        .unwrap();
    let report = world.tick(0).await.unwrap();

    assert_eq!(
        rental.next_payment_at,
        add_month(world.handle.time_seconds())
    );
    assert!(payments_of(&report.routines).is_empty());
    assert_eq!(bank_balance(&world, "test").await, 3000.0);
    assert_eq!(payment_dates(&world).await, [rental.next_payment_at]);
}
