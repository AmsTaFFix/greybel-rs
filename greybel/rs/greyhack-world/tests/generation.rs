use greyhack_behaviour::{DeviceKind, NetworkKind, ServiceId, SmartApplianceSettings};
use greyhack_world::{PlayerOptions, World, WorldOptions};
use greyhack_world_assets::content_file;
use greyhack_world_creation::{ComputerOptions, NetworkOptions};
use greyhack_world_services::RecordKind;

use crate::support::generation::add_typed_network;

#[tokio::test]
async fn should_configure_services_on_generated_computers() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let router = world
        .modules
        .creation
        .network_generation
        .add_network(&NetworkOptions {
            computers: Some(0),
            ..NetworkOptions::default()
        })
        .await
        .unwrap();
    let computer = world
        .modules
        .creation
        .network_generation
        .add_computer_to(
            router,
            &ComputerOptions {
                services: Some(vec![
                    "ssh".to_owned(),
                    "smtp".to_owned(),
                    "criminals".to_owned(),
                ]),
                ..ComputerOptions::default()
            },
        )
        .await
        .unwrap()
        .unwrap();

    for service in [ServiceId::Ssh, ServiceId::Smtp, ServiceId::Criminals] {
        assert!(
            world
                .modules
                .core
                .files
                .lookup
                .find_file(computer, service.config_path(), false)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            world
                .modules
                .core
                .files
                .lookup
                .find_file(computer, service.executable_path(), false)
                .await
                .unwrap()
                .is_some()
        );
    }

    assert_eq!(
        world
            .modules
            .core
            .files
            .lookup
            .read_content(computer, "/root/PoliceRecord.exe", false)
            .await
            .unwrap(),
        Some(format!(
            "{}:3306",
            world
                .modules
                .core
                .networks
                .topology
                .find_computer(computer)
                .await
                .unwrap()
                .unwrap()
                .local_ip
        ))
    );
}

#[tokio::test]
async fn should_generate_police_records_and_update_one_by_person_id() {
    let mut world = World::new(&PlayerOptions::default()).await.unwrap();
    let (router, computer) =
        add_typed_network(&mut world, NetworkKind::Police, "police.test").await;
    let network = world
        .modules
        .core
        .networks
        .settings
        .find_network(
            world
                .modules
                .core
                .networks
                .routers
                .find_router(router)
                .await
                .unwrap()
                .unwrap()
                .network,
        )
        .await
        .unwrap();

    assert_eq!(network.unwrap().kind, NetworkKind::Police);
    assert!(
        world
            .modules
            .core
            .computers
            .processes
            .has_service(computer, ServiceId::Criminals)
            .await
            .unwrap()
    );

    let records = world
        .modules
        .services
        .installer
        .read_service_records(computer, ServiceId::Criminals)
        .await
        .unwrap()
        .unwrap();

    assert!((15..=30).contains(&records.records.len()));
    assert_eq!(records.records[0].kind, RecordKind::Police);
    assert!(!records.records[0].offenses.as_ref().unwrap().is_empty());
    assert_eq!(records.records[0].grades, None);

    let mut updated_record = records.records[0].clone();

    updated_record.age = 99;
    world
        .modules
        .services
        .installer
        .update_service_record(computer, ServiceId::Criminals, updated_record.clone())
        .await
        .unwrap()
        .unwrap();

    let records = world
        .modules
        .services
        .installer
        .read_service_records(computer, ServiceId::Criminals)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(records.records[0], updated_record);
}

#[tokio::test]
async fn should_generate_student_records_and_viewers() {
    let mut world = World::new(&PlayerOptions::default()).await.unwrap();
    let (_, computer) =
        add_typed_network(&mut world, NetworkKind::University, "university.test").await;
    let records = world
        .modules
        .services
        .installer
        .read_service_records(computer, ServiceId::Students)
        .await
        .unwrap()
        .unwrap();

    assert!((15..=30).contains(&records.records.len()));
    assert_eq!(records.records[0].kind, RecordKind::Student);
    assert!(!records.records[0].grades.as_ref().unwrap().is_empty());
    assert_eq!(records.records[0].offenses, None);
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(computer, "/root/StudentsViewer.exe", false)
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn should_generate_bank_mail_and_shop_services() {
    let mut world = World::new(&PlayerOptions::default()).await.unwrap();
    let (_, bank) = add_typed_network(&mut world, NetworkKind::Bank, "bank.test").await;
    let (_, mail) = add_typed_network(&mut world, NetworkKind::MailService, "mail.test").await;
    let (_, shop) = add_typed_network(&mut world, NetworkKind::HackShop, "shop.test").await;

    assert!(
        world
            .modules
            .core
            .computers
            .processes
            .has_service(bank, ServiceId::BankAccount)
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(bank, ServiceId::BankAccount.config_path(), false)
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(
        world
            .modules
            .core
            .files
            .lookup
            .read_content(mail, ServiceId::Smtp.config_path(), false)
            .await
            .unwrap(),
        Some("mail.test".to_owned())
    );
    assert!(
        world
            .modules
            .core
            .computers
            .processes
            .has_service(shop, ServiceId::Repository)
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(shop, "/Public/htdocs/downloads/decipher", false)
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn should_create_device_kinds_and_npc_account_files() {
    let world = World::generate(&WorldOptions {
        seed: 7,
        networks: 16,
        ..WorldOptions::default()
    })
    .await
    .unwrap();
    let routers = world
        .modules
        .core
        .networks
        .routers
        .list_public_addresses()
        .await
        .unwrap();
    let mut kinds = std::collections::HashSet::new();
    let mut checked_npc = false;

    for address in routers {
        let Some(router) = world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&address)
            .await
            .unwrap()
        else {
            continue;
        };

        for computer in world
            .modules
            .core
            .networks
            .topology
            .list_devices(router.id)
            .await
            .unwrap()
        {
            let computer_row = world
                .modules
                .core
                .networks
                .topology
                .find_computer(computer)
                .await
                .unwrap()
                .unwrap();

            kinds.insert(computer_row.kind);

            match computer_row.kind {
                DeviceKind::Camera => {
                    assert!(
                        world
                            .modules
                            .core
                            .computers
                            .processes
                            .has_service(computer, ServiceId::Cam)
                            .await
                            .unwrap()
                    );
                    assert_eq!(
                        world
                            .modules
                            .core
                            .files
                            .lookup
                            .read_content(computer, "/Public/htdocs/website.html", false)
                            .await
                            .unwrap(),
                        Some(content_file("cctv").to_owned())
                    );
                    assert!(
                        world
                            .modules
                            .core
                            .computers
                            .users
                            .list_users(computer)
                            .await
                            .unwrap()
                            .iter()
                            .any(|user| user.name == "cctv")
                    );
                }
                DeviceKind::Microwave | DeviceKind::Fridge => {
                    assert!(
                        world
                            .modules
                            .smart_devices
                            .appliances
                            .smart_settings(computer)
                            .await
                            .unwrap()
                            .is_some()
                    );
                }
                DeviceKind::Smartphone => {
                    assert!(
                        world
                            .modules
                            .core
                            .files
                            .lookup
                            .find_file(computer, "/usr/bin/Clock.exe", false)
                            .await
                            .unwrap()
                            .is_some()
                    );
                }
                _ => {}
            }

            if !checked_npc {
                let npcs = world.modules.npcs.npcs.npcs_on(computer).await.unwrap();

                if let Some(npc) = npcs.first() {
                    let mail = world
                        .modules
                        .npcs
                        .mail
                        .mail_address(npc.person)
                        .await
                        .unwrap()
                        .unwrap();
                    let bank = world
                        .modules
                        .economy
                        .bank
                        .bank_number(npc.person)
                        .await
                        .unwrap()
                        .unwrap();
                    let mail_account = world
                        .modules
                        .npcs
                        .mail
                        .mail_account(&mail)
                        .await
                        .unwrap()
                        .unwrap();
                    let bank_account = world
                        .modules
                        .economy
                        .bank
                        .bank_account(&bank)
                        .await
                        .unwrap()
                        .unwrap();
                    let prefix = format!("/home/{}/Config", npc.user);

                    assert_eq!(
                        world
                            .modules
                            .core
                            .files
                            .lookup
                            .read_content(computer, &format!("{prefix}/Mail.txt"), false)
                            .await
                            .unwrap(),
                        Some(format!("{mail}:{}", mail_account.password_hash))
                    );
                    assert_eq!(
                        world
                            .modules
                            .core
                            .files
                            .lookup
                            .read_content(computer, &format!("{prefix}/Bank.txt"), false)
                            .await
                            .unwrap(),
                        Some(format!("{bank}:{}", bank_account.password_hash))
                    );

                    let mut has_phone_mail = false;

                    for device in world
                        .modules
                        .core
                        .networks
                        .topology
                        .list_devices(router.id)
                        .await
                        .unwrap()
                    {
                        if world
                            .modules
                            .core
                            .networks
                            .topology
                            .find_computer(device)
                            .await
                            .unwrap()
                            .unwrap()
                            .kind
                            != DeviceKind::Smartphone
                            || !world
                                .modules
                                .core
                                .computers
                                .users
                                .list_users(device)
                                .await
                                .unwrap()
                                .iter()
                                .any(|user| user.name == npc.user)
                        {
                            continue;
                        }

                        assert_eq!(
                            world
                                .modules
                                .core
                                .files
                                .lookup
                                .read_content(device, &format!("{prefix}/Mail.txt"), false)
                                .await
                                .unwrap(),
                            Some(format!("{mail}:{}", mail_account.password_hash))
                        );
                        has_phone_mail = true;
                    }

                    assert!(has_phone_mail);
                    checked_npc = true;
                }
            }
        }
    }

    for kind in [
        DeviceKind::Camera,
        DeviceKind::Microwave,
        DeviceKind::Fridge,
        DeviceKind::Smartphone,
    ] {
        assert!(kinds.contains(&kind), "missing generated {kind:?}");
    }

    assert!(checked_npc);
}

#[tokio::test]
async fn should_authenticate_cctv_and_install_adb_only_on_smartphones() {
    let world = World::generate(&WorldOptions {
        seed: 7,
        networks: 8,
        ..WorldOptions::default()
    })
    .await
    .unwrap();
    let mut camera = None;
    let mut phone = None;

    for address in world
        .modules
        .core
        .networks
        .routers
        .list_public_addresses()
        .await
        .unwrap()
    {
        let Some(router) = world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&address)
            .await
            .unwrap()
        else {
            continue;
        };

        for device in world
            .modules
            .core
            .networks
            .topology
            .list_devices(router.id)
            .await
            .unwrap()
        {
            let kind = world
                .modules
                .core
                .networks
                .topology
                .find_computer(device)
                .await
                .unwrap()
                .unwrap()
                .kind;

            if kind == DeviceKind::Camera && camera.is_none() {
                camera = Some(device);
            }

            if kind == DeviceKind::Smartphone && phone.is_none() {
                phone = Some(device);
            }
        }
    }

    let camera = camera.expect("a generated camera");
    let phone = phone.expect("a generated smartphone");

    assert_eq!(
        world
            .modules
            .smart_devices
            .cctv
            .access_cctv(camera, None)
            .await
            .unwrap()
            .unwrap(),
        None
    );
    assert_eq!(
        world
            .modules
            .smart_devices
            .cctv
            .access_cctv(camera, Some("wrong"))
            .await
            .unwrap(),
        Err(greyhack_world_smart_devices::CctvFailure::WrongPassword)
    );

    let password = world
        .modules
        .core
        .computers
        .users
        .list_users(camera)
        .await
        .unwrap()
        .into_iter()
        .find(|user| user.name == "cctv")
        .unwrap()
        .password;
    let access = world
        .modules
        .smart_devices
        .cctv
        .access_cctv(camera, Some(&password))
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    assert_eq!(
        access.local_ip,
        world
            .modules
            .core
            .networks
            .topology
            .find_computer(camera)
            .await
            .unwrap()
            .unwrap()
            .local_ip
    );

    let router = world
        .modules
        .core
        .networks
        .topology
        .find_router_of(camera)
        .await
        .unwrap()
        .unwrap();
    let appliance = world
        .modules
        .core
        .networks
        .topology
        .list_devices(router.id)
        .await
        .unwrap()[0];

    world
        .modules
        .smart_devices
        .appliances
        .save_smart_settings(
            appliance,
            Some(&SmartApplianceSettings::new("test/FR1", 600, 20)),
        )
        .await
        .unwrap();

    let mut broken_settings = world
        .modules
        .smart_devices
        .appliances
        .smart_settings(appliance)
        .await
        .unwrap()
        .unwrap();

    broken_settings.recovery_at = world.handle.time_seconds() + 1;
    world
        .modules
        .smart_devices
        .appliances
        .save_smart_settings(appliance, Some(&broken_settings))
        .await
        .unwrap();
    assert_eq!(
        world
            .modules
            .smart_devices
            .cctv
            .access_cctv(camera, Some(&password))
            .await
            .unwrap(),
        Err(greyhack_world_smart_devices::CctvFailure::NoExternalAccess)
    );
    world
        .modules
        .smart_devices
        .appliances
        .save_smart_settings(appliance, None)
        .await
        .unwrap();

    assert!(
        !world
            .modules
            .services
            .installer
            .install_smartphone_adb(camera)
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .services
            .installer
            .install_smartphone_adb(phone)
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .core
            .computers
            .processes
            .has_service(phone, ServiceId::Adb)
            .await
            .unwrap()
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(phone, ServiceId::Adb.config_path(), false)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        world
            .modules
            .core
            .files
            .lookup
            .find_file(phone, ServiceId::Adb.executable_path(), false)
            .await
            .unwrap()
            .is_some()
    );
}
