use greyhack_behaviour::{COMMUTE_SECONDS, NetworkKind, SECONDS_PER_DAY, day_of_year};
use greyhack_world::{World, WorldDatabase};
use greyhack_world_core::Database;
use greyhack_world_storage::sql::execute;
use turso::params;

use crate::support::npcs_jobs::{create_world_with_network, find_admin, public_ip};

#[tokio::test]
async fn should_count_late_npcs_as_logged_in_and_fire_on_the_third_strike() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let admin = world
        .modules
        .npcs
        .npcs
        .network_admin_person(network)
        .await
        .unwrap()
        .unwrap();
    let user = world
        .modules
        .npcs
        .npcs
        .npc(admin)
        .await
        .unwrap()
        .unwrap()
        .user;

    for strike in 1..=3 {
        world
            .modules
            .npcs
            .schedules
            .set_phone_alarm(&address, &user, 0, 0, true)
            .await
            .unwrap()
            .unwrap()
            .unwrap();

        let npc = world.modules.npcs.npcs.npc(admin).await.unwrap().unwrap();
        let work_start = npc.schedule.work1_start();
        let midnight = world.handle.time_seconds() / SECONDS_PER_DAY * SECONDS_PER_DAY;
        let mut work = midnight + work_start;

        while work <= world.handle.time_seconds() || !npc.schedule.is_in_work_block(work) {
            work += SECONDS_PER_DAY;
        }

        world
            .tick(work - world.handle.time_seconds())
            .await
            .unwrap();

        let late = world.modules.npcs.npcs.npc(admin).await.unwrap().unwrap();

        assert!(late.is_late_to_work(world.handle.time_seconds()).is_late);
        assert!(late.online, "a late administrator is logged in");

        world
            .tick(late.late_until.unwrap() - world.handle.time_seconds())
            .await
            .unwrap();

        let npc_after_alarm = world.modules.npcs.npcs.npc(admin).await.unwrap().unwrap();

        assert_eq!(
            npc_after_alarm.late_strikes,
            strike,
            "{npc_after_alarm:?} at {}",
            world.handle.time_seconds()
        );
        assert_eq!(npc_after_alarm.is_fired, strike == 3);
        assert_eq!(npc_after_alarm.late_until, None);
        assert!(!npc_after_alarm.alarm.is_modified);
    }

    let database = Database::open_in_memory().await.unwrap();

    world.save_into(&database).await.unwrap();

    let world_after_load = World::load(&database).await.unwrap();
    let npc = world_after_load
        .modules
        .npcs
        .npcs
        .npc(admin)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(npc.late_strikes, 3);
    assert!(npc.is_fired);
}

#[tokio::test]
async fn should_be_late_from_the_commute_until_the_deleted_alarm_wakes_the_npc() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let admin = find_admin(&world, network).await;
    let now = world.handle.time_seconds();

    world
        .modules
        .npcs
        .schedules
        .set_phone_alarm(&address, &admin.user, 0, 0, true)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let npc = world
        .modules
        .npcs
        .npcs
        .npc(admin.person)
        .await
        .unwrap()
        .unwrap();
    let commute = npc.schedule.work1_start() - COMMUTE_SECONDS;
    let midnight = now / SECONDS_PER_DAY * SECONDS_PER_DAY;
    let late_day = if now - midnight > commute {
        midnight + SECONDS_PER_DAY
    } else {
        midnight
    };
    let late_until = late_day + commute + 3 * 3_600;
    let at_deadline = npc.is_late_to_work(late_until);

    assert!(!npc.is_late_to_work(late_day + commute - 1).is_late);
    assert!(npc.is_late_to_work(late_day + commute).is_late);
    assert!(npc.is_late_to_work(late_until - 1).is_late);
    assert_eq!(npc.late_until, Some(late_until));
    assert!(!at_deadline.is_late && at_deadline.is_complete);
}

#[tokio::test]
async fn should_keep_the_lateness_when_the_alarm_changes_while_late() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let address = public_ip(&world, network).await;
    let admin = find_admin(&world, network).await;
    let now = world.handle.time_seconds();

    world
        .modules
        .npcs
        .schedules
        .set_phone_alarm(&address, &admin.user, 0, 0, true)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let commute = admin.schedule.work1_start() - COMMUTE_SECONDS;
    let midnight = now / SECONDS_PER_DAY * SECONDS_PER_DAY;
    let late_day = if now - midnight > commute {
        midnight + SECONDS_PER_DAY
    } else {
        midnight
    };

    world.tick(late_day + commute + 600 - now).await.unwrap();
    world
        .modules
        .npcs
        .schedules
        .set_phone_alarm(&address, &admin.user, 0, 0, false)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let npc = world
        .modules
        .npcs
        .npcs
        .npc(admin.person)
        .await
        .unwrap()
        .unwrap();

    assert!(npc.is_late_to_work(world.handle.time_seconds()).is_late);
    assert!(npc.alarm.is_modified);
}

#[tokio::test]
async fn should_carry_a_pending_lateness_over_when_a_saved_world_migrates() {
    let (world, network) = create_world_with_network(NetworkKind::Supermarket).await;
    let admin = find_admin(&world, network).await;
    let now = world.handle.time_seconds();
    let path = std::env::temp_dir().join(format!("npcs-lateness-{}.db", std::process::id()));
    let path = path.to_str().unwrap();
    let database = Database::open(path).await.unwrap();

    world.save_into(&database).await.unwrap();
    database
        .connection()
        .execute_batch(
            "ALTER TABLE npcs DROP COLUMN late_until;
ALTER TABLE npcs ADD COLUMN wake_up_time INTEGER;
ALTER TABLE npcs ADD COLUMN day_alarm INTEGER NOT NULL DEFAULT 0;
UPDATE schema_versions SET version = 1 WHERE domain = 'npcs';",
        )
        .await
        .unwrap();
    execute(
        &database.connection(),
        "UPDATE npcs SET wake_up_time = 36000, day_alarm = ?2 WHERE person_id = ?1",
        params![admin.person.0, day_of_year(now) + 1],
    )
    .await
    .unwrap();
    drop(database);

    let database = Database::open(path).await.unwrap();
    let world_after_load = World::load(&database).await.unwrap();
    let npcs = world_after_load
        .modules
        .npcs
        .npcs
        .npcs_in(network)
        .await
        .unwrap();

    for npc in npcs {
        let target = (npc.person == admin.person)
            .then_some(now / SECONDS_PER_DAY * SECONDS_PER_DAY + SECONDS_PER_DAY + 36_000);

        assert_eq!(npc.late_until, target);
    }

    drop(database);

    let _ = std::fs::remove_file(path);
}
