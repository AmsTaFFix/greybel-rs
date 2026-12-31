#[cfg(feature = "runtime-world")]
pub mod local;

use greyhack_world::{PlayerOptions, World, WorldDatabase, WorldOptions};
use greyhack_world_core::{CoinId, Computer, ComputerId, Database, Router, RouterId};
use greyhack_world_economy::SubWallet;
use greyhack_world_effects::WorkEnvelope;
use greyhack_world_libraries::Library;
use greyhack_world_traces::StrikeEvent;

#[must_use]
pub fn create_world_options(seed: u64, networks: u32) -> WorldOptions {
    WorldOptions {
        seed,
        networks,
        player: PlayerOptions::default(),
    }
}

pub async fn read_computer(world: &World, id: ComputerId) -> Computer {
    world
        .modules
        .core
        .networks
        .topology
        .find_computer(id)
        .await
        .expect("the world reads")
        .expect("the computer")
}

pub async fn read_router(world: &World, id: RouterId) -> Router {
    world
        .modules
        .core
        .networks
        .routers
        .find_router(id)
        .await
        .expect("the world reads")
        .expect("the router")
}

pub async fn read_routers(world: &World) -> Vec<Router> {
    let mut routers = Vec::new();

    for address in world
        .modules
        .core
        .networks
        .routers
        .list_public_addresses()
        .await
        .expect("the world reads")
    {
        if let Some(router) = world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&address)
            .await
            .expect("the world reads")
        {
            routers.push(router);
        }
    }

    routers
}

pub async fn read_computers(world: &World) -> Vec<Computer> {
    let mut computers = Vec::new();

    for router in read_routers(world).await {
        for id in world
            .modules
            .core
            .networks
            .topology
            .list_devices(router.id)
            .await
            .expect("the world reads")
        {
            if let Some(computer) = world
                .modules
                .core
                .networks
                .topology
                .find_computer(id)
                .await
                .expect("the world reads")
            {
                computers.push(computer);
            }
        }
    }

    computers
}

pub async fn change_computer<T>(
    world: &mut World,
    id: ComputerId,
    change: impl FnOnce(&mut Computer) -> T,
) -> T {
    let mut computer = read_computer(world, id).await;
    let result = change(&mut computer);

    world
        .modules
        .core
        .networks
        .topology
        .save_computer(&computer)
        .await
        .expect("the world writes");

    result
}

pub async fn change_router<T>(
    world: &mut World,
    id: RouterId,
    change: impl FnOnce(&mut Router) -> T,
) -> T {
    let mut router = read_router(world, id).await;
    let result = change(&mut router);

    world
        .modules
        .core
        .networks
        .routers
        .save_router(&router)
        .await
        .expect("the world writes");

    result
}

pub async fn has_computer(world: &World, id: ComputerId) -> bool {
    world
        .modules
        .core
        .networks
        .topology
        .find_computer(id)
        .await
        .expect("the world reads")
        .is_some()
}

pub async fn read_library(world: &World, computer: ComputerId, path: &str) -> Library {
    world
        .modules
        .libraries
        .generator
        .full_file_library(computer, path, true)
        .await
        .expect("the world reads")
        .expect("a library")
}

pub async fn save_copy(world: &mut World) -> Database {
    let database = Database::open_in_memory()
        .await
        .expect("an in-memory database");

    world.save_into(&database).await.expect("the world saves");

    database
}

#[must_use]
pub fn create_subwallet(coin: CoinId, user: &str, balance: f64) -> SubWallet {
    SubWallet {
        coin,
        user: user.to_owned(),
        password_hash: String::new(),
        balance,
        info: String::new(),
        wallet_user: user.to_owned(),
    }
}

pub async fn read_persistent_fingerprint(
    world: &World,
) -> (String, Vec<(String, Vec<ComputerId>)>) {
    let mut routers = Vec::new();

    for address in world
        .modules
        .core
        .networks
        .routers
        .list_public_addresses()
        .await
        .expect("the world reads")
    {
        let router = world
            .modules
            .core
            .networks
            .routers
            .find_router_at(&address)
            .await
            .expect("the world reads")
            .expect("the router");
        let devices = world
            .modules
            .core
            .networks
            .topology
            .list_devices(router.id)
            .await
            .expect("the world reads");

        routers.push((address, devices));
    }

    (world.date(), routers)
}

thread_local! {
    static WORK_LOGS: std::cell::RefCell<std::collections::HashMap<usize, std::rc::Rc<std::cell::RefCell<Vec<WorkEnvelope>>>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

pub fn drain_work_completions(world: &World) -> Vec<WorkEnvelope> {
    let events = &world.assembly.events;
    let key = std::rc::Rc::as_ptr(events) as usize;
    let ends = WORK_LOGS.with(|logs| {
        logs.borrow_mut()
            .entry(key)
            .or_insert_with(|| {
                let ends = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));

                events.subscribe({
                    let ends = ends.clone();

                    move |event: &greyhack_world_effects::WorkCompletion| {
                        if let Some(end) = event.take_envelope() {
                            ends.borrow_mut().push(end);
                        }
                    }
                });

                ends.clone()
            })
            .clone()
    });

    while !events.is_empty() {
        crate::future::block_on(events.dispatch_async()).expect("domain events dispatch");
    }

    ends.borrow_mut().drain(..).collect()
}

pub fn collect_strikes(world: &World) -> Vec<StrikeEvent> {
    let strikes = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));

    world.assembly.events.subscribe({
        let strikes = strikes.clone();

        move |event: &StrikeEvent| strikes.borrow_mut().push(*event)
    });
    world.dispatch_events();

    strikes.borrow_mut().drain(..).collect()
}
