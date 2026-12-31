use std::rc::Rc;
use std::sync::atomic::Ordering;

use support::{TestServices, create_database, insert_player};

use crate::{ComputerId, CoreModule, WorldRef};

#[path = "support/mod.rs"]
mod support;

#[tokio::test]
async fn should_load_the_state_a_commit_stored() {
    let database = create_database().await;
    let services = Rc::new(TestServices::default());
    let world = WorldRef::new(database.clone(), 7, ComputerId(0), 100);
    let registry = Rc::new(greyhack_world_modules::Registry::new(world.clone()));
    let core = CoreModule::new(&world, &registry);

    support::bind(&registry, &services);

    world.world_mut().player_person = insert_player(&database).await;
    world.world_mut().time_seconds = 160;

    core.commit().await.unwrap();

    let (loaded_world, loaded_core, loaded_registry) = CoreModule::load(&database).await.unwrap();

    support::bind(&loaded_registry, &services);
    loaded_core.load_state().await.unwrap();

    assert_eq!(loaded_world.world().seed, 7);
    assert_eq!(loaded_world.world().time_seconds, 160);
    assert_eq!(
        loaded_world.world().player_person,
        world.world().player_person
    );
    assert_eq!(loaded_world.world_seed(), world.world_seed());
}

#[tokio::test]
async fn should_fail_to_load_a_database_without_a_world() {
    let database = create_database().await;

    let load_result = CoreModule::load(&database).await;

    assert!(load_result.is_err());
}

#[tokio::test]
async fn should_ask_the_generator_for_the_router_of_an_unknown_address() {
    let database = create_database().await;
    let services = Rc::new(TestServices::default());
    let world = WorldRef::new(database, 1, ComputerId(0), 0);
    let registry = Rc::new(greyhack_world_modules::Registry::new(world.clone()));
    let core = CoreModule::new(&world, &registry);

    support::bind(&registry, &services);

    let whois = core.networks.dns.query_whois("8.8.8.8").await.unwrap();

    assert_eq!(whois, None);
    assert_eq!(services.generation_count.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn should_report_no_events_for_a_new_world() {
    let database = create_database().await;
    let world = WorldRef::new(database, 1, ComputerId(0), 0);

    let events_empty = world.events().is_empty();
    let changed_computers = world.world_mut().take_changed_computers();

    assert!(events_empty);
    assert!(changed_computers.is_empty());
}
