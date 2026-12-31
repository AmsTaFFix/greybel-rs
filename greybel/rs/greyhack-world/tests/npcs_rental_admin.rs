use greyhack_behaviour::{NetworkKind, RENTAL_ADMIN_PRICE, SubscriptionKind};
use greyhack_world_npcs::RentalAdminFailure;

use crate::support::npcs_jobs::{create_world_with_network, public_ip};

#[tokio::test]
async fn should_hire_a_rented_servers_admin_who_intercepts_while_alive() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;

    world
        .modules
        .core
        .networks
        .settings
        .set_network_kind(network, NetworkKind::RentServer)
        .await
        .unwrap();

    let fire_result_without_admin = world
        .modules
        .npcs
        .jobs
        .fire_rental_admin(&address)
        .await
        .unwrap();
    let admin_before_hire = world
        .modules
        .npcs
        .jobs
        .has_super_admin(network)
        .await
        .unwrap();
    let admin = world
        .modules
        .npcs
        .jobs
        .hire_rental_admin(&address)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let admin_after_hire = world
        .modules
        .npcs
        .jobs
        .has_super_admin(network)
        .await
        .unwrap();
    let second_hire = world
        .modules
        .npcs
        .jobs
        .hire_rental_admin(&address)
        .await
        .unwrap();
    let npc_row = world.modules.npcs.npcs.npc(admin).await.unwrap().unwrap();

    world.modules.npcs.jobs.set_dead(&npc_row).await.unwrap();

    let has_admin_after_death = world
        .modules
        .npcs
        .jobs
        .has_super_admin(network)
        .await
        .unwrap();

    // Rehiring removes the dead administrator's old charge before registering the replacement's charge.
    world
        .modules
        .economy
        .bank
        .deposit("test", 3000.0)
        .await
        .unwrap();

    let rehire_result = world
        .modules
        .npcs
        .jobs
        .hire_rental_admin(&address)
        .await
        .unwrap();
    let charge = world
        .modules
        .economy
        .bank
        .bank_subscription("test", SubscriptionKind::Admin)
        .await
        .unwrap()
        .map(|subscription| subscription.amount);
    let fire_result = world
        .modules
        .npcs
        .jobs
        .fire_rental_admin(&address)
        .await
        .unwrap();

    assert_eq!(
        fire_result_without_admin,
        Some(Err(RentalAdminFailure::NoAdmin))
    );
    assert!(!admin_before_hire);
    assert!(admin_after_hire);
    assert_eq!(second_hire, Some(Err(RentalAdminFailure::AdminExists)));
    assert!(!has_admin_after_death);
    assert!(matches!(rehire_result, Some(Ok(_))));
    assert_eq!(charge, Some(RENTAL_ADMIN_PRICE));
    assert_eq!(fire_result, Some(Ok(())));
    assert!(
        world
            .modules
            .economy
            .bank
            .bank_subscription("test", SubscriptionKind::Admin)
            .await
            .unwrap()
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
}
