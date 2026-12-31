use crate::support::guilds_records::{SHARES, create_world_with_companies, network_of};

#[tokio::test]
async fn should_find_the_majority_owner_only_above_half() {
    let (world, addresses) = create_world_with_companies(1).await;
    let network = network_of(&world, &addresses[0]).await;

    world
        .modules
        .guilds
        .guilds
        .set_company_shares(&addresses[0], "small", SHARES / 2)
        .await
        .unwrap();

    let owner_at_half = world
        .modules
        .guilds
        .guilds
        .company_majority_owner(network)
        .await
        .unwrap();

    world
        .modules
        .guilds
        .guilds
        .set_company_shares(&addresses[0], "big", SHARES / 2 + 1)
        .await
        .unwrap();

    let owner_above_half = world
        .modules
        .guilds
        .guilds
        .company_majority_owner(network)
        .await
        .unwrap();

    assert_eq!(owner_at_half, None);

    let (owner, percent) = owner_above_half.expect("an owner");

    assert_eq!(owner, "big");
    assert!(percent > 50.0);
}
