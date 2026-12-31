use greyhack_world_guilds::CrownShieldFailure;
use greyhack_world_libraries::ExploitLog;

use crate::support::guilds_records::{
    ADDRESS, LIBRARY_PATH, UNSEC_VALUE, create_crown_guild, create_guild,
    create_world_with_companies, has_crown, install_weakness,
};

#[tokio::test]
async fn should_protect_the_network_a_guild_hired_crownshield_for() {
    let (mut world, addresses) = create_world_with_companies(2).await;

    create_crown_guild(&mut world, "Owls", "owls-bank", &addresses[0]).await;

    let is_protected_before_hire = world
        .modules
        .guilds
        .guilds
        .has_crown_shield(&addresses[1])
        .await
        .unwrap();
    let hire_result = world
        .modules
        .guilds
        .guilds
        .hire_crown_shield("Owls", &addresses[1])
        .await
        .unwrap();
    let second_hire = world
        .modules
        .guilds
        .guilds
        .hire_crown_shield("Owls", &addresses[0])
        .await
        .unwrap();

    assert!(!is_protected_before_hire);
    assert_eq!(hire_result, Ok(()));
    assert!(
        world
            .modules
            .guilds
            .guilds
            .has_crown_shield(&addresses[1])
            .await
            .unwrap()
    );
    assert!(
        !world
            .modules
            .guilds
            .guilds
            .has_crown_shield(&addresses[0])
            .await
            .unwrap()
    );
    assert_eq!(second_hire, Err(CrownShieldFailure::AlreadyActive));
}

#[tokio::test]
async fn should_refuse_crownshield_without_the_crown_or_for_a_bad_address() {
    let (mut world, addresses) = create_world_with_companies(1).await;

    create_guild(&mut world, "Owls", "owls-bank", true).await;

    let hire_without_crown = world
        .modules
        .guilds
        .guilds
        .hire_crown_shield("Owls", &addresses[0])
        .await
        .unwrap();
    let lan_hire_result = world
        .modules
        .guilds
        .guilds
        .hire_crown_shield("Owls", "192.168.0.1")
        .await
        .unwrap();
    let unknown_guild_result = world
        .modules
        .guilds
        .guilds
        .hire_crown_shield("Nobody", &addresses[0])
        .await
        .unwrap();

    assert_eq!(hire_without_crown, Err(CrownShieldFailure::NoCrown));
    assert_eq!(lan_hire_result, Err(CrownShieldFailure::InvalidAddress));
    assert_eq!(
        unknown_guild_result,
        Err(CrownShieldFailure::UnknownGuild("Nobody".to_owned()))
    );
}

#[tokio::test]
async fn should_end_crownshield_when_the_guild_loses_the_crown() {
    let (mut world, addresses) = create_world_with_companies(2).await;

    create_crown_guild(&mut world, "Owls", "owls-bank", &addresses[0]).await;
    world
        .modules
        .guilds
        .guilds
        .hire_crown_shield("Owls", &addresses[1])
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .guilds
        .guilds
        .set_company_shares(&addresses[0], "owls-bank", 0)
        .await
        .unwrap();
    world.tick(60).await.unwrap();

    assert!(!has_crown(&world, "Owls").await);
    assert!(
        !world
            .modules
            .guilds
            .guilds
            .has_crown_shield(&addresses[1])
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .guilds
            .guilds
            .guilds()
            .await
            .unwrap()
            .iter()
            .all(|guild| guild.crown_shield_public_ip.is_empty())
    );
}

#[tokio::test]
async fn should_restart_a_network_that_gets_crownshield() {
    let (mut world, addresses) = create_world_with_companies(2).await;

    create_crown_guild(&mut world, "Owls", "owls-bank", &addresses[0]).await;

    let router = world
        .modules
        .core
        .networks
        .routers
        .find_router_at(&addresses[1])
        .await
        .unwrap()
        .unwrap();

    world
        .modules
        .guilds
        .guilds
        .hire_crown_shield("Owls", &addresses[1])
        .await
        .unwrap()
        .unwrap();

    let computer_row = world
        .modules
        .core
        .networks
        .topology
        .find_computer(router.id.computer())
        .await
        .unwrap()
        .unwrap();

    assert!(computer_row.is_rebooting(world.handle.time_seconds()));
}

#[tokio::test]
async fn should_interrupt_an_overflow_against_a_crownshield_network() {
    let (mut world, addresses) = create_world_with_companies(1).await;
    let computer = world.handle.player();
    let home_ip = world
        .modules
        .core
        .networks
        .topology
        .read_public_ip(computer)
        .await
        .unwrap();

    create_crown_guild(&mut world, "Owls", "owls-bank", &addresses[0]).await;
    install_weakness(&world, computer).await;

    let unshielded_report = world
        .modules
        .libraries
        .overflows
        .overflow_file(computer, LIBRARY_PATH, ADDRESS, UNSEC_VALUE, "")
        .await
        .unwrap();

    world
        .modules
        .guilds
        .guilds
        .hire_crown_shield("Owls", &home_ip)
        .await
        .unwrap()
        .unwrap();

    let shielded_report = world
        .modules
        .libraries
        .overflows
        .overflow_file(computer, LIBRARY_PATH, ADDRESS, UNSEC_VALUE, "")
        .await
        .unwrap();
    let missing_weakness_report = world
        .modules
        .libraries
        .overflows
        .overflow_file(computer, LIBRARY_PATH, "0x0", UNSEC_VALUE, "")
        .await
        .unwrap();

    assert_ne!(unshielded_report.log, ExploitLog::CrownShield);
    assert_eq!(shielded_report.log, ExploitLog::CrownShield);
    assert_eq!(missing_weakness_report.log, ExploitLog::MissingWeakness);
}
