use greyhack_world::{ScheduledRoutine, World};
use greyhack_world_core::{Computer, Hardware, Node, Port, Router, User};
use greyhack_world_economy::Coin;
use greyhack_world_libraries::Library;

use crate::support::{read_computers, read_routers};

#[derive(Debug, PartialEq)]
pub struct ComputerSnapshot {
    row: Computer,
    users: Vec<User>,
    ports: Vec<Port>,
    hardware: Hardware,
    nodes: Vec<Node>,
    libraries: Vec<Option<Library>>,
}

#[derive(Debug, PartialEq)]
pub struct WorldSnapshot {
    routers: Vec<(Router, Option<String>)>,
    computers: Vec<ComputerSnapshot>,
    coins: Vec<Coin>,
    routines: Vec<ScheduledRoutine>,
    date: String,
}

pub async fn capture_snapshot(world: &World) -> WorldSnapshot {
    let mut router_rows = Vec::new();

    for router in read_routers(world).await {
        let kernel = world
            .modules
            .core
            .networks
            .routers
            .read_kernel_version(router.id)
            .await
            .unwrap();

        router_rows.push((router, kernel));
    }

    let mut computer_rows = Vec::new();

    for computer in read_computers(world).await {
        let root = world
            .modules
            .core
            .files
            .lookup
            .find_root(computer.id)
            .await
            .unwrap()
            .expect("a root");
        let mut stack = vec![root];
        let mut nodes = Vec::new();
        let mut libraries = Vec::new();

        while let Some(node) = stack.pop() {
            let children = world
                .modules
                .core
                .files
                .lookup
                .list_children(&node)
                .await
                .unwrap();

            stack.extend(children.into_iter().rev());
            libraries.push(
                world
                    .modules
                    .libraries
                    .generator
                    .full_library_of(&node)
                    .await
                    .unwrap(),
            );
            nodes.push(node);
        }

        computer_rows.push(ComputerSnapshot {
            users: world
                .modules
                .core
                .computers
                .users
                .list_users(computer.id)
                .await
                .unwrap(),
            ports: world
                .modules
                .core
                .computers
                .processes
                .list_ports(computer.id)
                .await
                .unwrap(),
            hardware: world
                .modules
                .core
                .computers
                .hardware
                .read_hardware(computer.id)
                .await
                .unwrap(),
            row: computer,
            nodes,
            libraries,
        });
    }

    WorldSnapshot {
        routers: router_rows,
        computers: computer_rows,
        coins: world.modules.economy.coins.coins().await.unwrap(),
        routines: world.modules.routines.scheduled_routines().await.unwrap(),
        date: world.date(),
    }
}
