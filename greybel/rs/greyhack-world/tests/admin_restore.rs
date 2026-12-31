use greyhack_behaviour::{CLOCK_PROGRAM_PATH, DeviceKind, FileData, LIBRARY_FOLDER};
use greyhack_world_creation::NetworkOptions;
use greyhack_world_guilds::{AdminRestoreFailure, GuildDraft, GuildLayout, GuildsLayout};
use greyhack_world_libraries::LibraryReportFailure;

use crate::support::admin_restore::{
    LEVEL_EIGHT, LEVEL_FOUR, create_company, create_guild, versions,
};
use crate::support::library_updates::{SSH, create_world};
use crate::support::{read_computer, read_computers};

#[tokio::test]
async fn should_turn_admin_restore_off_for_no_more_companies_than_the_perks_allow() {
    let mut world = create_world().await;

    create_guild(&mut world, "Owls", "owls-bank", LEVEL_EIGHT, 1).await;

    let (first_company, _) = create_company(&mut world, "owls-bank").await;
    let (second_company, _) = create_company(&mut world, "owls-bank").await;

    let disable_result = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &first_company, false)
        .await
        .unwrap();
    let second_disable = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &first_company, false)
        .await
        .unwrap();
    let over_limit_result = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &second_company, false)
        .await
        .unwrap();
    let enable_result = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &first_company, true)
        .await
        .unwrap();
    let disable_after_reenable = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &second_company, false)
        .await
        .unwrap();

    assert_eq!(disable_result, Ok(()));
    assert_eq!(second_disable, Ok(()));
    assert_eq!(over_limit_result, Err(AdminRestoreFailure::OverLimit));
    assert_eq!(enable_result, Ok(()));
    assert_eq!(disable_after_reenable, Ok(()));
    assert!(
        !world
            .modules
            .guilds
            .guilds
            .is_admin_restore_off(&first_company)
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .guilds
            .guilds
            .is_admin_restore_off(&second_company)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn should_not_turn_admin_restore_off_below_the_level_that_may_invest() {
    let mut world = create_world().await;

    create_guild(&mut world, "Owls", "owls-bank", LEVEL_FOUR, 5).await;
    create_guild(&mut world, "Hawks", "hawks-bank", LEVEL_EIGHT, 0).await;

    let (owls_company, _) = create_company(&mut world, "owls-bank").await;
    let (hawks_company, _) = create_company(&mut world, "hawks-bank").await;

    let low_level_result = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &owls_company, false)
        .await
        .unwrap();
    let no_perks_result = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Hawks", &hawks_company, false)
        .await
        .unwrap();

    assert_eq!(low_level_result, Err(AdminRestoreFailure::OverLimit));
    assert_eq!(no_perks_result, Err(AdminRestoreFailure::OverLimit));
}

#[tokio::test]
async fn should_refuse_a_company_the_guild_does_not_own() {
    let mut world = create_world().await;

    create_guild(&mut world, "Owls", "owls-bank", LEVEL_EIGHT, 0).await;

    let (foreign_company, _) = create_company(&mut world, "someone").await;

    let unknown_guild_result = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Nobody", &foreign_company, false)
        .await
        .unwrap();
    let invalid_company_result = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", "not an address", false)
        .await
        .unwrap();
    let missing_company_result = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", "1.2.3.4", false)
        .await
        .unwrap();
    let foreign_company = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &foreign_company, false)
        .await
        .unwrap();

    assert_eq!(
        unknown_guild_result,
        Err(AdminRestoreFailure::UnknownGuild("Nobody".to_owned()))
    );
    assert_eq!(
        invalid_company_result,
        Err(AdminRestoreFailure::InvalidCompany)
    );
    assert_eq!(
        missing_company_result,
        Err(AdminRestoreFailure::UnknownCompany)
    );
    assert_eq!(foreign_company, Err(AdminRestoreFailure::NonGuildCompany));
}

#[tokio::test]
async fn should_turn_admin_restore_on_for_a_company_that_has_it_on() {
    let mut world = create_world().await;

    create_guild(&mut world, "Owls", "owls-bank", LEVEL_FOUR, 0).await;

    let (company, _) = create_company(&mut world, "owls-bank").await;

    let enable_result = world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &company, true)
        .await
        .unwrap();

    assert_eq!(enable_result, Ok(()));
    assert!(
        !world
            .modules
            .guilds
            .guilds
            .is_admin_restore_off(&company)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn should_forget_the_switch_of_a_company_the_guild_sold() {
    let mut world = create_world().await;

    create_guild(&mut world, "Owls", "owls-bank", LEVEL_EIGHT, 1).await;

    let (company, _) = create_company(&mut world, "owls-bank").await;

    world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &company, false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .guilds
        .guilds
        .set_company_shares(&company, "owls-bank", 0)
        .await
        .unwrap();
    world
        .modules
        .guilds
        .guilds
        .set_company_shares(&company, "owls-bank", 2_000_000)
        .await
        .unwrap();

    assert!(
        !world
            .modules
            .guilds
            .guilds
            .is_admin_restore_off(&company)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn should_forget_the_switch_of_a_company_the_guild_sold_control_of() {
    let mut world = create_world().await;

    create_guild(&mut world, "Owls", "owls-bank", LEVEL_EIGHT, 1).await;

    let (company, _) = create_company(&mut world, "owls-bank").await;

    world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &company, false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .guilds
        .guilds
        .set_company_shares(&company, "owls-bank", 1)
        .await
        .unwrap();
    world
        .modules
        .guilds
        .guilds
        .set_company_shares(&company, "owls-bank", 2_000_000)
        .await
        .unwrap();

    assert!(
        !world
            .modules
            .guilds
            .guilds
            .is_admin_restore_off(&company)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn should_keep_the_switch_of_a_company_the_guild_still_controls() {
    let mut world = create_world().await;

    create_guild(&mut world, "Owls", "owls-bank", LEVEL_EIGHT, 1).await;

    let (company, _) = create_company(&mut world, "owls-bank").await;

    world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &company, false)
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .guilds
        .guilds
        .set_company_shares(&company, "owls-bank", 1_500_000)
        .await
        .unwrap();

    assert!(
        world
            .modules
            .guilds
            .guilds
            .is_admin_restore_off(&company)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn should_skip_the_library_update_while_the_guild_has_admin_restore_off() {
    let mut world = create_world().await;

    create_guild(&mut world, "Owls", "owls-bank", LEVEL_EIGHT, 1).await;

    let (company, computers) = create_company(&mut world, "owls-bank").await;
    let versions_before = versions(&world, &computers).await;

    world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &company, false)
        .await
        .unwrap()
        .unwrap();

    let skipped_report = world
        .modules
        .libraries
        .updates
        .report_library_update(&company, SSH)
        .await
        .unwrap();
    let unknown_library_report = world
        .modules
        .libraries
        .updates
        .report_library_update(&company, "libnothing.so")
        .await
        .unwrap();
    let kept_versions = versions(&world, &computers).await;

    world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &company, true)
        .await
        .unwrap()
        .unwrap();

    let reported_update = world
        .modules
        .libraries
        .updates
        .report_library_update(&company, SSH)
        .await
        .unwrap();
    let versions_after = versions(&world, &computers).await;

    assert_eq!(
        skipped_report,
        Some(Err(LibraryReportFailure::AdminRestoreOff))
    );
    assert_eq!(
        unknown_library_report,
        Some(Err(LibraryReportFailure::AdminRestoreOff))
    );
    assert_eq!(versions_before, kept_versions);
    assert_eq!(reported_update, Some(Ok(())));
    assert_ne!(versions_before, versions_after);
}

#[tokio::test]
async fn should_not_skip_the_update_of_a_company_another_guild_turned_off() {
    let mut world = create_world().await;

    create_guild(&mut world, "Owls", "owls-bank", LEVEL_EIGHT, 1).await;

    let (company, _) = create_company(&mut world, "owls-bank").await;
    let (foreign_company, _) = create_company(&mut world, "someone").await;

    world
        .modules
        .guilds
        .guilds
        .set_admin_restore("Owls", &company, false)
        .await
        .unwrap()
        .unwrap();

    let foreign_report = world
        .modules
        .libraries
        .updates
        .report_library_update(&foreign_company, SSH)
        .await
        .unwrap();

    assert_eq!(foreign_report, Some(Ok(())));
}

#[tokio::test]
async fn should_mirror_the_admin_restore_state_of_the_guilds() {
    let mut world = create_world().await;
    let (company, computers) = create_company(&mut world, "owls-bank").await;
    let versions_before = versions(&world, &computers).await;
    let layout = GuildsLayout {
        guilds: vec![GuildLayout {
            draft: GuildDraft {
                name: "Owls".to_owned(),
                bank_account: "owls-bank".to_owned(),
                total_exp: LEVEL_EIGHT,
                investment_perks: 1,
                admin_restore_perks: 1,
                is_player_member: false,
                is_player_owner: false,
            },
            admin_restore_off_ips: vec![company.clone()],
            has_crown: false,
            crown_shield_public_ip: String::new(),
        }],
        ..GuildsLayout::default()
    };

    world
        .modules
        .guilds
        .guilds
        .mirror_guilds(&layout)
        .await
        .unwrap();

    assert!(
        world
            .modules
            .guilds
            .guilds
            .is_admin_restore_off(&company)
            .await
            .unwrap()
    );
    assert_eq!(
        world.modules.guilds.guilds.guilds().await.unwrap()[0].admin_restore_perks,
        1
    );
    assert_eq!(
        world
            .modules
            .libraries
            .updates
            .report_library_update(&company, SSH)
            .await
            .unwrap(),
        Some(Err(LibraryReportFailure::AdminRestoreOff))
    );
    assert_eq!(versions(&world, &computers).await, versions_before);
}

#[tokio::test]
async fn should_restore_an_npc_smartphone_with_the_network() {
    let world = create_world().await;
    let router = world
        .modules
        .creation
        .network_generation
        .add_network(&NetworkOptions {
            computers: Some(3),
            ..NetworkOptions::default()
        })
        .await
        .unwrap();
    let phones: Vec<_> = read_computers(&world)
        .await
        .into_iter()
        .filter(|computer| {
            computer.router == Some(router)
                && computer.kind == DeviceKind::Smartphone
                && computer.npc_owner.is_some()
        })
        .collect();
    let (phone, other_phone) = (&phones[0], &phones[1]);
    let files = &world.modules.core.files;

    files
        .changes
        .write_file(
            other_phone.id,
            "/root/note.txt",
            FileData::from_text("kept"),
        )
        .await
        .unwrap();

    let library_folder = files
        .lookup
        .find_folder(phone.id, LIBRARY_FOLDER, false)
        .await
        .unwrap()
        .expect("the smartphone's libraries");

    // A missing /lib is one of the game's ShouldRestore triggers (`RedGlobal.ShouldRestore`).
    files.changes.remove_node(&library_folder).await.unwrap();
    world
        .modules
        .creation
        .restores
        .restore_admin_network(phone.id)
        .await
        .unwrap();

    assert!(
        files
            .lookup
            .find_folder(phone.id, LIBRARY_FOLDER, false)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        files
            .lookup
            .find_file(phone.id, CLOCK_PROGRAM_PATH, false)
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(
        read_computer(&world, phone.id).await.npc_owner,
        phone.npc_owner
    );
    assert!(
        files
            .lookup
            .find_file(other_phone.id, "/root/note.txt", false)
            .await
            .unwrap()
            .is_some()
    );
}
