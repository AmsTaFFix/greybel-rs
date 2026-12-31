use std::rc::Rc;

use duplex_scheduler::ManualClock;
use greybel_test_support::local::run_local;
use greyhack_behaviour::{DeviceKind, ServiceId, hash_password};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_operations::WorldServer;
use serde_json::json;

use crate::support::admin_computer::create_player_server;
use crate::support::connect;
use crate::support::program::{
    AdminAccessCctv, AdminAddNetCard, AdminInstallSmartphoneAdb, AdminNpcLogin,
    AdminRegisterPassword, AdminServiceRecords, AdminSetLibraryVersion, AdminSetPortLibraryVersion,
    AdminUpdateServiceRecord, CctvAccess, Outcome,
};

#[test]
fn should_expose_world_setup_apis_through_operations() {
    run_local(async {
        let (server, public_ip, lan_ip, _) = create_player_server().await;
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;

        let add_outcome = runtime
            .channel
            .send(&AdminAddNetCard {
                program: session.program,
                public_ip: public_ip.clone().into(),
                lan_ip: lan_ip.clone().into(),
                wifi: true,
                monitor_support: true,
            })
            .unwrap()
            .await;
        let file_version_outcome = runtime
            .channel
            .send(&AdminSetLibraryVersion {
                program: session.program,
                public_ip: public_ip.clone().into(),
                lan_ip: lan_ip.clone().into(),
                path: "/lib/libssh.so".into(),
                version: "9.8.7".into(),
            })
            .unwrap()
            .await;
        let port_version_outcome = runtime
            .channel
            .send(&AdminSetPortLibraryVersion {
                program: session.program,
                public_ip: public_ip.into(),
                lan_ip: lan_ip.into(),
                port: 22,
                version: "8.7.6".into(),
            })
            .unwrap()
            .await;
        let hash = runtime
            .channel
            .send(&AdminRegisterPassword {
                program: session.program,
                password: "standalone".into(),
            })
            .unwrap()
            .await;

        assert_eq!(add_outcome, Ok(true));
        assert_eq!(file_version_outcome, Ok(true));
        assert_eq!(port_version_outcome, Ok(true));
        assert_eq!(hash, Ok(hash_password("standalone")));

        let world = server.world().await;
        let player = world.handle.player();

        assert!(
            world
                .modules
                .core
                .networks
                .net_cards
                .list_net_cards(player)
                .await
                .unwrap()
                .last()
                .unwrap()
                .wifi
        );
        assert_eq!(
            world
                .modules
                .core
                .computers
                .hardware
                .find_port(player, 22)
                .await
                .unwrap()
                .unwrap()
                .version,
            "8.7.6"
        );
        assert_eq!(
            world
                .modules
                .core
                .computers
                .users
                .find_password_of_hash(&hash_password("standalone"))
                .await
                .unwrap(),
            Some("standalone".to_owned())
        );
    });
}

#[test]
fn should_expose_sql_viewer_read_and_update_channels() {
    run_local(async {
        let world = World::new(&PlayerOptions::default()).await.unwrap();
        let player = world.handle.player();

        world
            .modules
            .services
            .installer
            .install_service(player, ServiceId::Criminals, "1.0.0")
            .await
            .unwrap();

        let mut database = world
            .modules
            .core
            .files
            .lookup
            .find_file(player, ServiceId::Criminals.config_path(), false)
            .await
            .unwrap()
            .unwrap();

        database.data_mut().unwrap().content = serde_json::to_string(&json!({
            "records": [{"kind": 2, "person_id": "person-1", "full_name": "Before"}]
        }))
        .unwrap();
        world
            .modules
            .core
            .files
            .changes
            .save_node(&database)
            .await
            .unwrap();

        let public_ip = world
            .modules
            .core
            .networks
            .topology
            .read_public_ip(player)
            .await
            .unwrap();
        let lan_ip = world
            .modules
            .core
            .networks
            .topology
            .find_computer(player)
            .await
            .unwrap()
            .unwrap()
            .local_ip;
        let server = WorldServer::new(world, Rc::new(ManualClock::new_constant()))
            .await
            .unwrap();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;

        let records = runtime
            .channel
            .send(&AdminServiceRecords {
                program: session.program,
                public_ip: public_ip.clone().into(),
                lan_ip: lan_ip.clone().into(),
                service: "criminals".into(),
            })
            .unwrap()
            .await
            .unwrap()
            .unwrap();

        assert!(records.contains("Before"));

        let update_outcome = runtime
            .channel
            .send(&AdminUpdateServiceRecord {
                program: session.program,
                public_ip: public_ip.clone().into(),
                lan_ip: lan_ip.clone().into(),
                service: "criminals".into(),
                record: serde_json::to_string(&json!({
                    "kind": 2, "person_id": "person-1", "full_name": "After"
                }))
                .unwrap()
                .into(),
            })
            .unwrap()
            .await;

        assert_eq!(update_outcome, Ok(Outcome::True));

        let records = runtime
            .channel
            .send(&AdminServiceRecords {
                program: session.program,
                public_ip: public_ip.into(),
                lan_ip: lan_ip.into(),
                service: "criminals".into(),
            })
            .unwrap()
            .await
            .unwrap()
            .unwrap();

        assert!(records.contains("After"));
        assert!(!records.contains("Before"));
    });
}

#[test]
fn should_expose_the_cctv_browser_channel() {
    run_local(async {
        let world = World::new(&PlayerOptions::default()).await.unwrap();
        let player = world.handle.player();
        let mut computer = world
            .modules
            .core
            .networks
            .topology
            .find_computer(player)
            .await
            .unwrap()
            .unwrap();

        computer.kind = DeviceKind::Camera;
        world
            .modules
            .core
            .networks
            .topology
            .save_computer(&computer)
            .await
            .unwrap();

        let public_ip = world
            .modules
            .core
            .networks
            .topology
            .read_public_ip(player)
            .await
            .unwrap();
        let lan_ip = computer.local_ip.clone();
        let password = world
            .modules
            .core
            .computers
            .users
            .list_users(player)
            .await
            .unwrap()[0]
            .password
            .clone();
        let server = WorldServer::new(world, Rc::new(ManualClock::new_constant()))
            .await
            .unwrap();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;

        let prompt = runtime
            .channel
            .send(&AdminAccessCctv {
                program: session.program,
                public_ip: public_ip.clone().into(),
                lan_ip: lan_ip.clone().into(),
                password: None,
            })
            .unwrap()
            .await;

        assert_eq!(prompt, Ok(CctvAccess::Prompt));

        let access = runtime
            .channel
            .send(&AdminAccessCctv {
                program: session.program,
                public_ip: public_ip.clone().into(),
                lan_ip: lan_ip.clone().into(),
                password: Some(password.into()),
            })
            .unwrap()
            .await;

        assert!(matches!(access, Ok(CctvAccess::Data(_))));
    });
}

#[test]
fn should_expose_smartphone_adb_installation() {
    run_local(async {
        let world = World::new(&PlayerOptions::default()).await.unwrap();
        let player = world.handle.player();
        let mut computer = world
            .modules
            .core
            .networks
            .topology
            .find_computer(player)
            .await
            .unwrap()
            .unwrap();

        computer.kind = DeviceKind::Smartphone;
        world
            .modules
            .core
            .networks
            .topology
            .save_computer(&computer)
            .await
            .unwrap();

        let public_ip = world
            .modules
            .core
            .networks
            .topology
            .read_public_ip(player)
            .await
            .unwrap();
        let lan_ip = computer.local_ip.clone();
        let server = WorldServer::new(world, Rc::new(ManualClock::new_constant()))
            .await
            .unwrap();
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;

        let install_outcome = runtime
            .channel
            .send(&AdminInstallSmartphoneAdb {
                program: session.program,
                public_ip: public_ip.into(),
                lan_ip: lan_ip.into(),
            })
            .unwrap()
            .await;

        assert_eq!(install_outcome, Ok(true));
        assert!(
            server
                .world()
                .await
                .modules
                .core
                .computers
                .processes
                .has_service(player, ServiceId::Adb)
                .await
                .unwrap()
        );
    });
}

#[test]
fn should_route_an_admin_npc_login_to_its_computer() {
    run_local(async {
        let (server, public_ip, lan_ip, _) = create_player_server().await;
        let runtime = connect(&server);
        let session = runtime.start("/bin/tool").await;
        let user = server
            .change_world(async |world| {
                let player = world.handle.player();

                world
                    .modules
                    .core
                    .computers
                    .users
                    .list_users(player)
                    .await
                    .unwrap()[0]
                    .name
                    .clone()
            })
            .await;

        let login_outcome = runtime
            .channel
            .send(&AdminNpcLogin {
                program: session.program,
                address: public_ip.clone().into(),
                lan_ip: lan_ip.clone().into(),
                user: user.clone().into(),
            })
            .unwrap()
            .await;
        let missing_login_outcome = runtime
            .channel
            .send(&AdminNpcLogin {
                program: session.program,
                address: "203.0.113.1".into(),
                lan_ip: "192.168.0.99".into(),
                user: user.into(),
            })
            .unwrap()
            .await;

        assert_eq!(login_outcome, Ok(true));
        assert_eq!(missing_login_outcome, Ok(false));
    });
}
