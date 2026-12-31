use greybel_test_support::future::block_on;
use greybel_test_support::interpreter::create_constant_clock_options;
use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::{GuildsReply, NetworkSnapshot};
use greyhack_world::World;
use greyhack_world_guilds::{CompanyLayout, GuildDraft, GuildLayout, GuildsLayout};

use super::intrinsics::{build_world_from_snapshot, run_many_with_world};
use super::parity::{Outcome, build_outcomes_from_runs, collect_game_outcomes, without_users};

pub const LEVEL_FIVE: u32 = 275 * 25;

pub fn to_guilds_layout(reply: &GuildsReply) -> GuildsLayout {
    GuildsLayout {
        guilds: reply
            .guilds
            .iter()
            .map(|guild| GuildLayout {
                draft: GuildDraft {
                    name: guild.name.clone(),
                    bank_account: guild.bank_account.clone(),
                    total_exp: guild.total_exp,
                    investment_perks: guild.investment_perks,
                    admin_restore_perks: guild.admin_restore_perks,
                    is_player_member: guild.player_member,
                    is_player_owner: guild.player_owner,
                },
                admin_restore_off_ips: guild
                    .admin_restore_exclusions
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
                has_crown: guild.has_crown,
                crown_shield_public_ip: guild.crown_shield_public_ip.clone(),
            })
            .collect(),
        companies: reply
            .companies
            .iter()
            .map(|company| CompanyLayout {
                public_ip: company.public_ip.clone(),
                seed: company.seed,
                holders: company
                    .holders
                    .iter()
                    .map(|holder| (holder.bank_account.clone(), holder.shares))
                    .collect(),
            })
            .collect(),
        shields: reply
            .shields
            .iter()
            .map(|shield| (shield.public_ip.clone(), shield.guild_name.clone()))
            .collect(),
    }
}

pub fn build_mirrored_world(user: &str, snapshot: &NetworkSnapshot, reply: &GuildsReply) -> World {
    let world = build_world_from_snapshot(user, snapshot);

    block_on(
        world
            .modules
            .guilds
            .guilds
            .mirror_guilds(&to_guilds_layout(reply)),
    )
    .expect("the guilds are mirrored");

    world
}

pub fn collect_mirrored_outcomes(
    scripts: &[&str],
    user: &str,
    snapshot: &NetworkSnapshot,
    reply: &GuildsReply,
) -> Vec<Outcome> {
    let results = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                run_many_with_world(
                    scripts,
                    user,
                    build_mirrored_world(user, snapshot, reply),
                    create_constant_clock_options,
                )
            })
            .join()
            .expect("the intrinsics run")
    });

    build_outcomes_from_runs(scripts, results)
}

pub async fn compare_with_guilds(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    company_ips: &[String],
    scripts: &[String],
) -> Vec<Outcome> {
    compare_with_guilds_and_label(client, user, snapshot, company_ips, "guilds", scripts).await
}

pub async fn compare_with_guilds_and_label(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    company_ips: &[String],
    label: &str,
    scripts: &[String],
) -> Vec<Outcome> {
    let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
    let reply = client
        .query_guilds(company_ips)
        .await
        .expect("the guilds are read");
    // A shell reward from a normal user's weakness names a user the game picks at random (`ScriptsUtil.GetShellUser`).
    let expected_outcomes =
        without_users(collect_mirrored_outcomes(&scripts, user, snapshot, &reply));
    let actual_outcomes = without_users(collect_game_outcomes(client, &scripts).await);

    assert_eq!(actual_outcomes, expected_outcomes, "{label}");

    actual_outcomes
}
