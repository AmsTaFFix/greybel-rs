use greyhack_behaviour::SECONDS_PER_DAY;
use greyhack_world::{PlayerOptions, World};
use greyhack_world_creation::NetworkOptions;

#[tokio::test]
async fn should_register_every_lazy_dependency() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();

    assert_eq!(
        world.registry.missing_services(),
        Vec::<&'static str>::new()
    );
    assert_eq!(world.assembly.routes.len(), 236);
}

#[tokio::test]
async fn should_hide_an_npcs_smartphone_while_the_npc_isnt_at_work() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let router = world
        .modules
        .creation
        .network_generation
        .add_network(&NetworkOptions::default())
        .await
        .unwrap();
    let network = world
        .modules
        .core
        .networks
        .find_router(router)
        .await
        .unwrap()
        .unwrap()
        .network;
    let phone = world
        .modules
        .core
        .computers
        .list_computers_in(network)
        .await
        .unwrap()
        .into_iter()
        .find(|computer| computer.npc_owner.is_some())
        .expect("the network has an NPC's smartphone");
    let owner = world
        .modules
        .npcs
        .npcs
        .npc(phone.npc_owner.unwrap())
        .await
        .unwrap()
        .unwrap();
    let schedule = owner.schedule.clone();
    let start = world.handle.time_seconds();
    let mut times = (start..start + 7 * SECONDS_PER_DAY).step_by(900);
    let at_work_time = times.clone().find(|at| schedule.is_at_work(*at)).unwrap();
    let off_work_time = times.find(|at| !schedule.is_at_work(*at)).unwrap();

    world.handle.world_mut().time_seconds = at_work_time;

    let lan = world
        .modules
        .core
        .networks
        .lan
        .build_lan(network)
        .await
        .unwrap()
        .unwrap();
    let is_visible = !lan.node(lan.find(&phone.local_ip).unwrap()).hidden;

    world.handle.world_mut().time_seconds = off_work_time;

    let lan = world
        .modules
        .core
        .networks
        .lan
        .build_lan(network)
        .await
        .unwrap()
        .unwrap();
    let is_hidden = lan.node(lan.find(&phone.local_ip).unwrap()).hidden;

    assert!(is_visible);
    assert!(is_hidden);
}

#[tokio::test]
async fn should_kill_the_npcs_who_walk_to_an_overridden_appliance_soon() {
    let world = World::new(&PlayerOptions::default()).await.unwrap();
    let router = world
        .modules
        .creation
        .network_generation
        .add_network(&NetworkOptions::default())
        .await
        .unwrap();
    let network = world
        .modules
        .core
        .networks
        .find_router(router)
        .await
        .unwrap()
        .unwrap()
        .network;
    let computers = world
        .modules
        .core
        .computers
        .list_computers_in(network)
        .await
        .unwrap();
    let phone = computers
        .iter()
        .find(|computer| computer.npc_owner.is_some())
        .expect("the network has an NPC's smartphone")
        .clone();
    let npc = phone.npc_owner.unwrap();
    let schedule = world
        .modules
        .npcs
        .npcs
        .npc(npc)
        .await
        .unwrap()
        .unwrap()
        .schedule;
    let monday = 946_857_600 + 7 * SECONDS_PER_DAY;
    let walk_time = (monday..monday + SECONDS_PER_DAY)
        .step_by(60)
        .find(|at| schedule.is_appliance_walk_imminent(*at) && schedule.is_at_work(*at + 6 * 60))
        .expect("the NPC walks to the appliance during the break");

    world.handle.world_mut().time_seconds = walk_time;

    let killed_npcs = world
        .modules
        .npcs
        .schedules
        .kill_npcs_at_appliance(phone.id)
        .await
        .unwrap();
    let is_alive_before_accident = !world
        .modules
        .npcs
        .npcs
        .npc(npc)
        .await
        .unwrap()
        .unwrap()
        .is_dead(walk_time + 5 * 60 - 1);

    world.handle.world_mut().time_seconds = walk_time + 6 * 60;

    let lan = world
        .modules
        .core
        .networks
        .lan
        .build_lan(network)
        .await
        .unwrap()
        .unwrap();
    let is_hidden = lan.node(lan.find(&phone.local_ip).unwrap()).hidden;
    let second_kill = world
        .modules
        .npcs
        .schedules
        .kill_npcs_at_appliance(phone.id)
        .await
        .unwrap();

    assert!(killed_npcs.contains(&npc));
    assert!(is_alive_before_accident);
    assert!(
        world
            .modules
            .npcs
            .npcs
            .npc(npc)
            .await
            .unwrap()
            .unwrap()
            .is_dead(world.handle.time_seconds())
    );
    assert!(is_hidden);
    assert!(!second_kill.contains(&npc));
}
