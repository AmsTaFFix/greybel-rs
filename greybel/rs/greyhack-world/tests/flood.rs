use greyhack_world::{PlayerOptions, World};
use greyhack_world_intrusion::Flood;

use crate::support::flood::is_rebooting;

#[tokio::test]
async fn should_reboot_a_computer_once_enough_addresses_flood_it() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let target = world.handle.player();

    let first_flood = world
        .modules
        .intrusion
        .floods
        .flood(target, "1.1.1.1", 2)
        .await
        .unwrap();

    assert!(matches!(first_flood, Flood::Active(_)));
    assert!(!is_rebooting(&world).await);
    assert_eq!(
        world
            .modules
            .intrusion
            .floods
            .flood(target, "2.2.2.2", 2)
            .await
            .unwrap(),
        Flood::Reboot
    );
    assert!(is_rebooting(&world).await);
}

#[tokio::test]
async fn should_count_an_address_flooding_twice_once() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let target = world.handle.player();

    for _ in 0..2 {
        let flood = world
            .modules
            .intrusion
            .floods
            .flood(target, "1.1.1.1", 2)
            .await
            .unwrap();

        assert!(matches!(flood, Flood::Active(_)));
    }

    assert_eq!(
        world
            .modules
            .intrusion
            .floods
            .flood(target, "2.2.2.2", 2)
            .await
            .unwrap(),
        Flood::Reboot
    );
}

#[tokio::test]
async fn should_forget_a_flood_once_its_script_stops() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let target = world.handle.player();
    let Flood::Active(work) = world
        .modules
        .intrusion
        .floods
        .flood(target, "1.1.1.1", 2)
        .await
        .unwrap()
    else {
        panic!("the first flood waits");
    };

    assert!(world.modules.intrusion.floods.cancel(work).await.unwrap());

    let second_flood = world
        .modules
        .intrusion
        .floods
        .flood(target, "2.2.2.2", 2)
        .await
        .unwrap();

    assert!(matches!(second_flood, Flood::Active(_)));
    assert!(!is_rebooting(&world).await);
}

#[tokio::test]
async fn should_start_counting_again_after_a_reboot() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let target = world.handle.player();

    world
        .modules
        .intrusion
        .floods
        .flood(target, "1.1.1.1", 2)
        .await
        .unwrap();
    world
        .modules
        .intrusion
        .floods
        .flood(target, "2.2.2.2", 2)
        .await
        .unwrap();

    let flood_after_reboot = world
        .modules
        .intrusion
        .floods
        .flood(target, "1.1.1.1", 2)
        .await
        .unwrap();

    assert!(matches!(flood_after_reboot, Flood::Active(_)));
}
