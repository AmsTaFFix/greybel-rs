use greyhack_world::World;
use greyhack_world_core::ComputerId;
use greyhack_world_guilds::GuildDraft;

use super::library_updates::{SSH_PATH, create_network_with_versions, version_of};

const ALL_SHARES: u32 = 2_000_000;

pub const LEVEL_EIGHT: u32 = 275 * 64;

pub const LEVEL_FOUR: u32 = 275 * 16;

pub async fn create_guild(
    world: &mut World,
    name: &str,
    account: &str,
    total_exp: u32,
    perks: u32,
) {
    world
        .modules
        .guilds
        .guilds
        .create_guild(&GuildDraft {
            name: name.to_owned(),
            bank_account: account.to_owned(),
            total_exp,
            investment_perks: 5,
            admin_restore_perks: perks,
            is_player_member: false,
            is_player_owner: false,
        })
        .await
        .unwrap()
        .unwrap();
}

pub async fn create_company(world: &mut World, account: &str) -> (String, Vec<ComputerId>) {
    let (public_ip, computers) = create_network_with_versions(world, &["1.0.0", "1.0.1"]).await;

    assert!(
        world
            .modules
            .guilds
            .guilds
            .set_company_shares(&public_ip, account, ALL_SHARES)
            .await
            .unwrap()
    );

    (public_ip, computers)
}

pub async fn versions(world: &World, computers: &[ComputerId]) -> Vec<String> {
    let mut found_versions = Vec::new();

    for computer in computers {
        found_versions.push(version_of(world, *computer, SSH_PATH).await);
    }

    found_versions
}
