use std::cell::RefCell;
use std::rc::Rc;

use greybel_interpreter::{InterpreterOptions, Stdout};
use greybel_test_support::editor::io::MarkedStdout;
use greybel_test_support::future::block_on;
use greybel_test_support::game::headless::Game;
use greybel_test_support::greyhack::run_in_server_at_path;
use greybel_test_support::interpreter::create_constant_clock;
use greyhack_test_support_client::protocol::test_support::{
    GameEndReply, GuildsReply, LanNodeKind, NetworkSnapshot,
};
use greyhack_test_support_client::{ExecutionStep, GuildSetup, TestClient};
use greyhack_world::{World, WorldDatabase};
use greyhack_world_core::{ComputerId, Database, TraceKind};
use greyhack_world_operations::WorldServer;
use tokio::sync::mpsc;

use super::game::{
    connect_test_client, create_empty_network, join_fixture, join_network, setup_player,
};
use super::intrinsics::PROGRAM_NAME;
use super::parity_bank_payments::RENTAL_AMOUNT;
use super::parity_guilds::build_mirrored_world;
use super::parity_traces::{LEVEL_FIVE, TraceState, collect_game_traces, collect_world_traces};
use super::steps::SteppedStdin;

pub async fn collect_traces_while_waiting(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    guilds: &GuildsReply,
    script: &str,
) -> (TraceState, TraceState) {
    let expected_traces = std::thread::scope(|scope| {
        scope
            .spawn(|| collect_world_traces_while_waiting(script, user, snapshot, guilds))
            .join()
            .expect("the stepped intrinsics run")
    });
    let mut step = client
        .execute_until_input(script, "/project/test.src", "/project", PROGRAM_NAME)
        .await
        .expect("the script starts");
    let mut actual_traces = None;

    while let ExecutionStep::Input = step {
        // The game starts a trace in a task of its own.
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;

        actual_traces = Some(collect_game_traces(
            &client.query_traces().await.expect("the traces are read"),
        ));
        step = client.type_input("").await.expect("the input is typed");
    }

    (
        actual_traces.expect("the script waited for input"),
        expected_traces,
    )
}

fn collect_world_traces_while_waiting(
    script: &str,
    user: &str,
    snapshot: &NetworkSnapshot,
    guilds: &GuildsReply,
) -> TraceState {
    let world = build_mirrored_world(user, snapshot, guilds);

    greybel_test_support::local::run_local(async move {
        let server = WorldServer::with_database(
            world,
            Database::open_in_memory()
                .await
                .expect("an in-memory database"),
            create_constant_clock(),
        )
        .await
        .expect("the world is written to the database");
        let stdout = Rc::new(MarkedStdout::default());
        let (requests, mut input_requests) = mpsc::unbounded_channel();
        let options = InterpreterOptions {
            stdout: Rc::clone(&stdout) as Rc<dyn Stdout>,
            stdin: Rc::new(SteppedStdin { requests }),
            ..InterpreterOptions::new(Rc::new(duplex_scheduler::TokioScheduler::new()))
        };
        let path = format!("/home/{user}/{PROGRAM_NAME}");
        let observed_traces = RefCell::new(None);
        let driver = async {
            while let Some(reply) = input_requests.recv().await {
                let traces = server
                    .change_world(async |world| collect_world_traces(world))
                    .await;

                observed_traces.replace(Some(traces));

                let _ = reply.send(String::new());
            }
        };
        let (_, ()) = tokio::join!(
            run_in_server_at_path(&server, script, user, true, &path, options),
            driver
        );

        observed_traces
            .take()
            .expect("the script waited for input in the copy")
    })
}

#[derive(Debug, PartialEq)]
pub struct GameOverState {
    pub computer_exists: bool,
    pub payments: Vec<(&'static str, i64, Vec<String>)>,
    pub network_disabled: bool,
    pub network_home: bool,
    pub rentals: Vec<(String, bool)>,
}

pub fn observe_ended_game(
    reply: &GameEndReply,
    number: &str,
    network_address: &str,
) -> GameOverState {
    GameOverState {
        computer_exists: reply.computer_exists,
        payments: reply
            .subscriptions
            .iter()
            .filter(|payment| payment.bank == number)
            .map(|payment| {
                (
                    match payment.kind.as_ref() {
                        "BANK" => "Bank",
                        "RENTED" => "Rented",
                        "ADMIN" => "Admin",
                        other => panic!("the game's payment kind {other}"),
                    },
                    payment.amount,
                    payment.public_ips.iter().map(ToString::to_string).collect(),
                )
            })
            .collect(),
        network_disabled: reply.is_network_disabled,
        network_home: reply.network_home,
        rentals: reply
            .rentals
            .iter()
            .filter(|rental| rental.public_ip == network_address)
            .map(|rental| (rental.public_ip.clone(), rental.home))
            .collect(),
    }
}

pub fn observe_ended_world(
    world: &World,
    computer: greyhack_world_core::ComputerId,
    number: &str,
    network_address: &str,
) -> GameOverState {
    let computer_row = block_on(world.modules.core.networks.topology.find_computer(computer))
        .expect("the computer is read");
    let rental_home = computer_row
        .as_ref()
        .map(|computer| computer.rental_home_ip.as_str())
        .unwrap_or_default();
    let payments: Vec<_> = block_on(world.modules.economy.bank.bank_subscriptions())
        .expect("the payments are read")
        .into_iter()
        .filter(|payment| payment.bank == number)
        .collect();
    let rentals = payments
        .iter()
        .filter(|payment| payment.kind == greyhack_behaviour::SubscriptionKind::Rented)
        .flat_map(|payment| {
            payment
                .public_ips
                .iter()
                .map(|address| (address.clone(), address == rental_home))
        })
        .collect();
    let router = block_on(
        world
            .modules
            .core
            .networks
            .routers
            .find_router_at(network_address),
    )
    .expect("the network is read");
    let network_disabled = router.as_ref().is_some_and(|router| {
        block_on(
            world
                .modules
                .core
                .networks
                .settings
                .is_inactive(router.id.computer()),
        )
        .expect("the disabled state is read")
    });
    let network_home = router.as_ref().is_some_and(|router| {
        block_on(
            world
                .modules
                .core
                .networks
                .settings
                .is_home_network(router.id.computer()),
        )
        .expect("the home state is read")
    });
    let payments = payments
        .into_iter()
        .map(|payment| {
            (
                match payment.kind {
                    greyhack_behaviour::SubscriptionKind::Bank => "Bank",
                    greyhack_behaviour::SubscriptionKind::Rented => "Rented",
                    greyhack_behaviour::SubscriptionKind::Admin => "Admin",
                },
                payment.amount,
                payment.public_ips,
            )
        })
        .collect();

    GameOverState {
        computer_exists: computer_row.is_some(),
        payments,
        network_disabled,
        network_home,
        rentals,
    }
}

pub async fn strike(strikes: u32) {
    let game = Game::start(env!("CARGO_TARGET_TMPDIR"));
    let client = connect_test_client(&game).await;
    let user = setup_player(&client).await;
    let home = client.network_state().await.unwrap().public_ip;
    let suffix = std::process::id() % 10000;
    let bank = client
        .setup_blockchain(&format!("Gu{suffix}"), &format!("u{suffix}"))
        .await
        .unwrap()
        .bank_number
        .clone();
    // Use a fresh listed company because reused game worlds retain previously purchased shares.
    let network = create_empty_network(&client, "Supermercados").await;
    let snapshot = join_fixture(&client, &network).await;
    let address = snapshot.public_ip.clone();

    client
        .setup_guild(GuildSetup {
            name: format!("Owls{suffix}"),
            bank_account: bank.clone(),
            total_exp: LEVEL_FIVE,
            investment_perks: 1,
            join: true,
            company_ip: address.clone(),
            crown: false,
            shield_ip: String::new(),
            admin_restore_perks: 0,
            admin_restore_off: false,
        })
        .await
        .unwrap();
    client
        .rent_network(&address, RENTAL_AMOUNT, true)
        .await
        .unwrap();

    let guilds = client
        .query_guilds(std::slice::from_ref(&address))
        .await
        .expect("the guilds are read");
    let before_snapshot = client.network_state().await.expect("the network is read");
    let mirrored_home = before_snapshot
        .nodes
        .iter()
        .find_map(|node| match &node.node {
            LanNodeKind::Computer(computer) if computer.player => Some(computer),
            _ => None,
        })
        .expect("the player is in the snapshot")
        .rental_home_ip
        .clone();

    assert_eq!(
        mirrored_home, address,
        "the home rental is visible in the snapshot before mirroring"
    );
    assert!(
        before_snapshot.home,
        "the router's home marker is in the snapshot"
    );

    let world = build_mirrored_world(&user, &before_snapshot, &guilds);

    block_on(
        world
            .modules
            .core
            .networks
            .settings
            .set_home_network(&address, before_snapshot.home),
    )
    .expect("the snapshot's home marker is mirrored");

    assert!(
        collect_game_holders(&guilds)
            .iter()
            .any(|(account, _)| *account == bank),
        "the guild's shares are in the game before the strike: {:?}",
        collect_game_holders(&guilds)
    );

    let player = world.handle.player();
    let router = block_on(world.modules.core.networks.routers.find_router_at(&address))
        .expect("the router is read")
        .expect("the company's router")
        .id
        .computer();

    block_on(
        world
            .modules
            .traces
            .traces
            .set_strikes(u8::try_from(strikes - 1).unwrap()),
    )
    .expect("the strikes are set");
    block_on(
        world
            .modules
            .traces
            .traces
            .strike_player(router, TraceKind::Active),
    )
    .expect("the strike is given");
    // Dispatch explicitly because the world server delivers game-over events at the end of each cycle.
    block_on(world.registry.events().dispatch_async()).expect("the strike is dispatched");
    if strikes == 3 {
        // Move to the home network before game over to avoid the same-network reset.
        join_network(&client, &home).await;
    }

    let ended_reply = client
        .end_game(strikes, &address)
        .await
        .expect("the game gives the strike");
    let after_guilds = client
        .query_guilds(std::slice::from_ref(&address))
        .await
        .expect("the guilds are read");

    let observed_state = observe_ended_game(&ended_reply, &bank, &address);

    assert_eq!(
        observe_ended_world(&world, player, &bank, &address),
        observed_state
    );
    assert_eq!(
        collect_world_guild_exp(&world),
        collect_game_guild_exp(&after_guilds)
    );
    if strikes == 3 {
        assert!(
            ended_reply.rentals.iter().all(|rental| !rental.home),
            "game over clears every rental's home flag"
        );
    }

    assert_eq!(
        collect_world_holders(&world, router),
        collect_game_holders(&after_guilds)
    );
    assert_eq!(ended_reply.computer_exists, strikes < 3);
    assert_eq!(ended_reply.is_network_disabled, strikes == 3);
    assert_eq!(ended_reply.network_home, strikes < 3);
    assert!(
        observed_state
            .payments
            .iter()
            .any(|(kind, _, ips)| { *kind == "Rented" && ips.contains(&address) }),
        "the RENTED payment contains the fixture network"
    );
    if strikes == 3 {
        assert!(
            observed_state
                .payments
                .iter()
                .all(|(kind, _, _)| *kind != "Bank"),
            "RemovePayments stops and removes BANK"
        );
    }

    assert_eq!(
        block_on(world.modules.traces.traces.strikes()).unwrap(),
        if strikes < 3 {
            u8::try_from(strikes).expect("strike counts below three fit u8")
        } else {
            0
        }
    );

    client.shutdown();
}

fn collect_world_guild_exp(world: &greyhack_world::World) -> Vec<(String, u32, bool)> {
    block_on(world.modules.guilds.guilds.guilds())
        .expect("the guilds are read")
        .into_iter()
        .map(|guild| (guild.name, guild.total_exp, guild.is_player_member))
        .collect()
}

fn collect_game_guild_exp(
    reply: &greyhack_test_support_client::protocol::test_support::GuildsReply,
) -> Vec<(String, u32, bool)> {
    reply
        .guilds
        .iter()
        .map(|guild| (guild.name.clone(), guild.total_exp, guild.player_member))
        .collect()
}

fn collect_world_holders(world: &greyhack_world::World, router: ComputerId) -> Vec<(String, u32)> {
    let network = block_on(world.modules.core.networks.topology.find_computer(router))
        .expect("the router is read")
        .expect("the company's router")
        .network;

    block_on(world.modules.guilds.guilds.company_stakes(network))
        .expect("the shares are read")
        .into_iter()
        .map(|stake| (stake.bank_account, stake.shares))
        .collect()
}

fn collect_game_holders(
    reply: &greyhack_test_support_client::protocol::test_support::GuildsReply,
) -> Vec<(String, u32)> {
    reply
        .companies
        .iter()
        .flat_map(|company| company.holders.iter())
        .map(|holder| (holder.bank_account.clone(), holder.shares))
        .collect()
}
