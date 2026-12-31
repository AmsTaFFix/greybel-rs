use greyhack_behaviour::SubscriptionKind;

use crate::support::economy_bank::create_bank_world;

#[tokio::test]
async fn should_apply_only_due_subscriptions_and_record_insufficient_funds() {
    let world = create_bank_world(100.0, 20.0).await;

    assert!(
        world
            .modules
            .economy
            .bank
            .add_subscription("source", SubscriptionKind::Bank, 50, "")
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .economy
            .bank
            .add_subscription("destination", SubscriptionKind::Rented, 50, "")
            .await
            .unwrap()
    );

    world
        .modules
        .economy
        .bank
        .run_subscription_payments()
        .await
        .unwrap();
    assert!(
        world
            .modules
            .economy
            .bank
            .bank_account("source")
            .await
            .unwrap()
            .unwrap()
            .transactions
            .is_empty()
    );

    world.modules.routines.set_date("03/Jan/2001 - 06:00");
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
        .bank_account("source")
        .await
        .unwrap()
        .unwrap();
    let failed_account = world
        .modules
        .economy
        .bank
        .bank_account("destination")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(paid_account.money, 50.0);
    assert_eq!(paid_account.transactions.len(), 1);
    assert_eq!(paid_account.transactions[0].amount, -50);
    assert_eq!(paid_account.transactions[0].reason, "Monthly Payment");
    assert!(paid_account.transactions[0].success);
    assert_eq!(failed_account.money, 20.0);
    assert_eq!(failed_account.transactions.len(), 1);
    assert_eq!(failed_account.transactions[0].amount, -50);
    assert!(!failed_account.transactions[0].success);

    world
        .modules
        .economy
        .bank
        .run_subscription_payments()
        .await
        .unwrap();
    assert_eq!(
        world
            .modules
            .economy
            .bank
            .bank_account("source")
            .await
            .unwrap()
            .unwrap()
            .money,
        50.0
    );
    assert_eq!(
        world
            .modules
            .economy
            .bank
            .bank_account("source")
            .await
            .unwrap()
            .unwrap()
            .transactions
            .len(),
        1
    );

    world
        .modules
        .economy
        .bank
        .add_subscription("source", SubscriptionKind::Bank, 25, "")
        .await
        .unwrap();
    assert_eq!(
        world
            .modules
            .economy
            .bank
            .bank_subscription("source", SubscriptionKind::Bank)
            .await
            .unwrap()
            .unwrap()
            .amount,
        75
    );
    world
        .modules
        .economy
        .bank
        .add_subscription("source", SubscriptionKind::Bank, -75, "")
        .await
        .unwrap();
    assert!(
        world
            .modules
            .economy
            .bank
            .bank_subscription("source", SubscriptionKind::Bank)
            .await
            .unwrap()
            .is_none()
    );
}
