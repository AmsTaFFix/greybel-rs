use greybel_test_support::future::block_on;
use greyhack_behaviour::{NetworkKind, generate_license_plate};
use greyhack_world::World;

use crate::support::save_copy;
use crate::support::scripts::run_on_host;
use crate::support::traffic::{TrafficWorld, create_traffic_world, enable_override};

#[test]
fn should_expose_traffic_credentials_and_locate_a_vehicle() {
    let TrafficWorld { world, plate, .. } = create_traffic_world();
    let unknown = generate_license_plate(&world.handle.world_seed(), "1.2.3.4", "nobody").unwrap();
    let code = format!(
        "device = include_lib(\"/lib/libtrafficnet.so\")\nprint device.get_credentials_info\nprint device.locate_vehicle(\"{plate}\", \"secret\")\nprint device.locate_vehicle(\"{plate}\", \"bad\")\nprint device.locate_vehicle(\"nope\", \"secret\")\nprint device.locate_vehicle(\"{unknown}\", \"secret\")"
    );

    let (output, error, _) = run_on_host(&code, world, true);

    assert_eq!(error, None);
    assert_eq!(
        output,
        "Commissioner Alice alice\n1\nerror: Incorrect password. Access denied.\nerror: Invalid license plate.\nlocate_vehicle: License plate not found."
    );
}

#[test]
fn should_throttle_camera_calls() {
    let TrafficWorld { world, .. } = create_traffic_world();
    let code = r#"
device = include_lib("/lib/libtrafficnet.so")
print device.camera_link_system
print device.camera_link_system
"#;

    let (output, error, _) = run_on_host(code, world, true);

    assert_eq!(error, None);
    assert!(output.starts_with("1\nError: Unable to use the camera at this time. Too many calls."));
}

#[tokio::test]
async fn should_preserve_traffic_network_state() {
    let TrafficWorld {
        mut world,
        network,
        driver,
        ..
    } = create_traffic_world();
    let database = save_copy(&mut world).await;

    let restored_world = World::load(&database).await.unwrap();

    assert_eq!(
        restored_world
            .modules
            .core
            .networks
            .settings
            .find_network(network)
            .await
            .unwrap()
            .unwrap()
            .kind,
        NetworkKind::Police
    );
    assert_eq!(
        restored_world
            .modules
            .smart_devices
            .traffic
            .traffic_credentials(network)
            .await
            .unwrap()
            .unwrap()
            .name,
        "Alice alice"
    );
    assert!(
        restored_world
            .modules
            .npcs
            .npcs
            .npc(driver)
            .await
            .unwrap()
            .unwrap()
            .license_plate
            .is_some()
    );
}

#[test]
fn should_kill_the_driver_of_a_located_car_and_block_the_cameras_for_24_hours() {
    let TrafficWorld {
        mut world,
        network,
        plate,
        driver,
    } = create_traffic_world();

    enable_override(&mut world, network);

    let code = format!(
        r#"
device = include_lib("/lib/libtrafficnet.so")
admin = __get_internal_greybel()
print admin.traffic_accident
print device.locate_vehicle("{plate}", "secret")
print admin.traffic_accident
print device.camera_link_system
print device.locate_vehicle("{plate}", "secret")
"#
    );

    let (output, error, restored_world) = run_on_host(&code, world, true);

    assert_eq!(error, None);
    assert_eq!(
        output,
        "0\n1\n1\nError: This user cannot access the global camera system for another 12 hours.\nError: This user cannot access the global camera system for another 12 hours."
    );
    assert!(
        restored_world
            .modules
            .smart_devices
            .traffic
            .has_traffic_cooldown()
    );
    assert!(
        block_on(
            restored_world
                .modules
                .smart_devices
                .traffic
                .traffic(network)
        )
        .unwrap()
        .override_used_flag
    );
    assert!(
        block_on(restored_world.modules.npcs.npcs.npc(driver))
            .unwrap()
            .unwrap()
            .dead_at
            .is_some()
    );
}

#[test]
fn should_expire_the_traffic_cooldown_after_twelve_hours() {
    let TrafficWorld {
        mut world,
        network,
        plate,
        ..
    } = create_traffic_world();

    enable_override(&mut world, network);
    block_on(
        world
            .modules
            .smart_devices
            .traffic
            .locate_vehicle(network, &plate, "secret", true),
    )
    .unwrap()
    .unwrap();

    assert!(block_on(world.modules.smart_devices.traffic.traffic_accident()).unwrap());
    assert!(!block_on(world.modules.smart_devices.traffic.traffic_accident()).unwrap());
    block_on(world.tick(43_199)).unwrap();
    assert!(world.modules.smart_devices.traffic.has_traffic_cooldown());
    block_on(world.tick(1)).unwrap();
    assert!(!world.modules.smart_devices.traffic.has_traffic_cooldown());
}

#[tokio::test]
async fn should_preserve_the_traffic_cooldown_and_override_flag() {
    let TrafficWorld {
        mut world,
        network,
        plate,
        ..
    } = create_traffic_world();

    enable_override(&mut world, network);
    world
        .modules
        .smart_devices
        .traffic
        .locate_vehicle(network, &plate, "secret", true)
        .await
        .unwrap()
        .unwrap();

    assert!(
        world
            .modules
            .smart_devices
            .traffic
            .traffic_accident()
            .await
            .unwrap()
    );

    let database = save_copy(&mut world).await;

    let restored_world = World::load(&database).await.unwrap();

    assert!(
        restored_world
            .modules
            .smart_devices
            .traffic
            .has_traffic_cooldown()
    );

    let traffic = restored_world
        .modules
        .smart_devices
        .traffic
        .traffic(network)
        .await
        .unwrap();

    assert!(traffic.override_enabled_flag);
    assert!(traffic.override_used_flag);
}
