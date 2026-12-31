use greyhack_world_guilds::{GuildDraft, GuildFailure};

use crate::support::guilds_records::{create_guild, create_world_with_companies};

#[tokio::test]
async fn should_not_create_a_guild_twice() {
    let (mut world, _) = create_world_with_companies(0).await;
    let create_draft = |name: &str, account: &str| GuildDraft {
        name: name.to_owned(),
        bank_account: account.to_owned(),
        total_exp: 0,
        investment_perks: 0,
        admin_restore_perks: 0,
        is_player_member: false,
        is_player_owner: false,
    };

    create_guild(&mut world, "Owls", "owls-bank", false).await;

    let name = world
        .modules
        .guilds
        .guilds
        .create_guild(&create_draft("Owls", "other"))
        .await
        .unwrap();
    let account = world
        .modules
        .guilds
        .guilds
        .create_guild(&create_draft("Hawks", "owls-bank"))
        .await
        .unwrap();

    assert_eq!(name, Err(GuildFailure::NameInUse("Owls".to_owned())));
    assert_eq!(
        account,
        Err(GuildFailure::AccountInUse("owls-bank".to_owned()))
    );
}
