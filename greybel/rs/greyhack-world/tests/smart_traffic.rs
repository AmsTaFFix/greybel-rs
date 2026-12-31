use greyhack_behaviour::{JobRole, NetworkKind, generate_license_plate};
use greyhack_world_smart_devices::TrafficFailure;

use crate::support::npcs_jobs::{create_world_with_network, public_ip};
use crate::support::smart_traffic::find_commute_time;

#[tokio::test]
async fn should_locate_a_driving_npcs_car_and_kill_them_in_an_accident() {
    let (world, police) = create_world_with_network(NetworkKind::Police).await;
    let credentials = world
        .modules
        .smart_devices
        .traffic
        .traffic_credentials(police)
        .await
        .unwrap()
        .unwrap();
    let password = world
        .modules
        .core
        .computers
        .find_user(credentials.computer, &credentials.user)
        .await
        .unwrap()
        .unwrap()
        .password;
    let driver = world
        .modules
        .npcs
        .npcs
        .npcs_in(police)
        .await
        .unwrap()
        .remove(0);
    let secret = world.handle.world_seed().clone();
    let address = public_ip(&world, police).await;
    let plate = generate_license_plate(&secret, &address, &driver.user).unwrap();

    world
        .modules
        .npcs
        .jobs
        .set_npc_job(driver.person, driver.job_role, Some(plate.clone()))
        .await
        .unwrap();

    let driver = world
        .modules
        .npcs
        .npcs
        .npc(driver.person)
        .await
        .unwrap()
        .unwrap();
    let mut traffic = world
        .modules
        .smart_devices
        .traffic
        .traffic(police)
        .await
        .unwrap();

    traffic.override_enabled_flag = true;
    world
        .modules
        .smart_devices
        .traffic
        .save_traffic(police, &traffic)
        .await
        .unwrap();

    world.handle.world_mut().time_seconds = find_commute_time(&world, &driver, false);

    let parked_result = world
        .modules
        .smart_devices
        .traffic
        .locate_vehicle(police, &plate, &password, true)
        .await
        .unwrap();
    let wrong_password_result = world
        .modules
        .smart_devices
        .traffic
        .locate_vehicle(police, &plate, "wrong", true)
        .await
        .unwrap();
    let invalid_plate_result = world
        .modules
        .smart_devices
        .traffic
        .locate_vehicle(police, "nope", &password, true)
        .await
        .unwrap();
    let secret = world.handle.world_seed().clone();
    let unknown_plate_result = world
        .modules
        .smart_devices
        .traffic
        .locate_vehicle(
            police,
            &generate_license_plate(&secret, "1.2.3.4", "nobody").unwrap(),
            &password,
            true,
        )
        .await
        .unwrap();
    let has_accident_while_parked = world
        .modules
        .smart_devices
        .traffic
        .traffic_accident()
        .await
        .unwrap();

    world.handle.world_mut().time_seconds = find_commute_time(&world, &driver, true);

    let driving_result = world
        .modules
        .smart_devices
        .traffic
        .locate_vehicle(police, &plate, &password, true)
        .await
        .unwrap();
    let has_accident = world
        .modules
        .smart_devices
        .traffic
        .traffic_accident()
        .await
        .unwrap();
    let cooldown_result = world
        .modules
        .smart_devices
        .traffic
        .locate_vehicle(police, &plate, &password, true)
        .await
        .unwrap();
    let npc_after_death = world
        .modules
        .npcs
        .npcs
        .npc(driver.person)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(parked_result, Err(TrafficFailure::UnavailableDriver));
    assert_eq!(
        wrong_password_result,
        Err(TrafficFailure::IncorrectPassword)
    );
    assert_eq!(invalid_plate_result, Err(TrafficFailure::InvalidPlate));
    assert_eq!(unknown_plate_result, Err(TrafficFailure::UnknownPlate));
    assert!(!has_accident_while_parked);
    assert_eq!(driving_result, Ok(()));
    assert!(has_accident);
    assert_eq!(cooldown_result, Err(TrafficFailure::Cooldown));
    assert!(npc_after_death.is_dead(world.handle.time_seconds() + 6 * 60));
    assert!(
        world
            .modules
            .smart_devices
            .traffic
            .traffic(police)
            .await
            .unwrap()
            .override_used_flag
    );
    assert_ne!(credentials.job_role, JobRole::None);
}
