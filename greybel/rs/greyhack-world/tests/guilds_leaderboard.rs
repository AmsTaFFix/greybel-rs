use greyhack_behaviour::JobRole;
use greyhack_world_guilds::GuildDraft;

use crate::support::guilds_records::{
    DAY, LEVEL_FIVE, SHARES, create_guild, create_world_with_companies, has_crown, network_of, own,
};

#[tokio::test]
async fn should_give_the_crown_after_fifteen_days_of_leading() {
    let (mut world, addresses) = create_world_with_companies(1).await;

    create_guild(&mut world, "Owls", "owls-bank", true).await;
    own(&mut world, &addresses[0], "owls-bank").await;
    world.tick(0).await.unwrap();

    world.tick(15 * DAY - 1).await.unwrap();

    let has_crown_before_deadline = has_crown(&world, "Owls").await;

    world.tick(DAY).await.unwrap();

    assert!(!has_crown_before_deadline);
    assert!(has_crown(&world, "Owls").await);
}

#[tokio::test]
async fn should_not_count_a_company_beyond_the_guilds_licences() {
    let (mut world, addresses) = create_world_with_companies(1).await;

    world
        .modules
        .guilds
        .guilds
        .create_guild(&GuildDraft {
            name: "Owls".to_owned(),
            bank_account: "owls-bank".to_owned(),
            total_exp: LEVEL_FIVE,
            investment_perks: 0,
            admin_restore_perks: 0,
            is_player_member: false,
            is_player_owner: false,
        })
        .await
        .unwrap()
        .unwrap();
    own(&mut world, &addresses[0], "owls-bank").await;

    let ranking = world
        .modules
        .guilds
        .guilds
        .compute_guild_leaderboard()
        .await
        .unwrap();

    assert_eq!(ranking.len(), 1);
    assert_eq!(ranking[0].total_points, 0);
}

#[tokio::test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "Database.GetGuildRanking applies the DDoS factor with C# floats and Math.Round"
)]
async fn should_lower_a_guilds_points_by_a_fifth_for_a_day_after_a_ddos() {
    let (mut world, addresses) = create_world_with_companies(1).await;

    create_guild(&mut world, "Owls", "owls-bank", false).await;
    own(&mut world, &addresses[0], "owls-bank").await;

    let points_before = world
        .modules
        .guilds
        .guilds
        .compute_guild_leaderboard()
        .await
        .unwrap()[0]
        .total_points;

    let is_penalty_applied = world
        .modules
        .guilds
        .guilds
        .apply_ddos_leaderboard_penalty(&addresses[0])
        .await
        .unwrap();
    let points_during_penalty = world
        .modules
        .guilds
        .guilds
        .compute_guild_leaderboard()
        .await
        .unwrap()[0]
        .total_points;

    world.tick(DAY + 1).await.unwrap();

    assert!(is_penalty_applied);
    assert_eq!(
        points_during_penalty,
        (points_before as f64 * 0.8).round_ties_even() as i64
    );
    assert_eq!(
        world
            .modules
            .guilds
            .guilds
            .compute_guild_leaderboard()
            .await
            .unwrap()[0]
            .total_points,
        points_before
    );
}

#[tokio::test]
async fn should_not_penalize_a_ddos_on_a_company_no_guild_owns() {
    let (world, addresses) = create_world_with_companies(1).await;

    world
        .modules
        .guilds
        .guilds
        .set_company_shares(&addresses[0], "someone", SHARES)
        .await
        .unwrap();

    let is_penalty_applied = world
        .modules
        .guilds
        .guilds
        .apply_ddos_leaderboard_penalty(&addresses[0])
        .await
        .unwrap();

    assert!(!is_penalty_applied);
}

#[tokio::test]
async fn should_halve_a_guilds_points_while_a_companys_administrator_is_missing() {
    let (mut world, addresses) = create_world_with_companies(1).await;
    let network = network_of(&world, &addresses[0]).await;
    let admin = world
        .modules
        .npcs
        .npcs
        .network_admin_person(network)
        .await
        .unwrap()
        .unwrap();
    let user = world
        .modules
        .npcs
        .npcs
        .npc(admin)
        .await
        .unwrap()
        .unwrap()
        .user;

    create_guild(&mut world, "Owls", "owls-bank", false).await;
    own(&mut world, &addresses[0], "owls-bank").await;

    let points_before = world
        .modules
        .guilds
        .guilds
        .compute_guild_leaderboard()
        .await
        .unwrap()[0]
        .total_points;

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&addresses[0], &user)
        .await
        .unwrap();

    let points_without_admin = world
        .modules
        .guilds
        .guilds
        .compute_guild_leaderboard()
        .await
        .unwrap()[0]
        .total_points;

    world
        .modules
        .npcs
        .jobs
        .hire_npc(&addresses[0], JobRole::Admin)
        .await
        .unwrap();

    let points_after_rehire = world
        .modules
        .guilds
        .guilds
        .compute_guild_leaderboard()
        .await
        .unwrap()[0]
        .total_points;

    world.tick(5 * DAY).await.unwrap();

    let points_during_recovery = world
        .modules
        .guilds
        .guilds
        .compute_guild_leaderboard()
        .await
        .unwrap()[0]
        .total_points;

    world.tick(DAY).await.unwrap();

    assert!(points_without_admin < points_before);
    assert_eq!(points_after_rehire, points_without_admin);
    assert!(points_during_recovery >= points_after_rehire);
    assert!(
        world
            .modules
            .guilds
            .guilds
            .compute_guild_leaderboard()
            .await
            .unwrap()[0]
            .total_points
            >= points_during_recovery
    );
}
