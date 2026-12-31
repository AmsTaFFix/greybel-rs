use greybel_test_support::future::block_on;
use greybel_test_support::greyhack::run_on_host_at;
use greybel_test_support::interpreter::create_constant_clock_options;
use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::{
    NetworkSnapshot, TraceComputer, TracesReply,
};
use greyhack_world::World;

use super::intrinsics::PROGRAM_NAME;
use super::parity::{assert_success, collect_game_outcomes};
use super::parity_guilds::build_mirrored_world;
use super::remote::ServiceAccount;

pub const LEVEL_FIVE: u32 = 275 * 25;

pub type TraceState = (Vec<(String, String)>, Vec<(String, String)>, u32);

pub fn collect_game_traces(reply: &TracesReply) -> TraceState {
    let to_pair =
        |computer: &TraceComputer| (computer.public_ip.clone(), computer.local_ip.clone());

    (
        reply.active.iter().map(to_pair).collect(),
        reply.passive.iter().map(to_pair).collect(),
        reply.strikes,
    )
}

pub fn collect_world_traces(world: &World) -> TraceState {
    let to_pair = |computer| {
        (
            block_on(
                world
                    .modules
                    .core
                    .networks
                    .topology
                    .read_public_ip(computer),
            )
            .unwrap(),
            block_on(world.modules.core.networks.topology.find_computer(computer))
                .unwrap()
                .unwrap()
                .local_ip,
        )
    };
    let active = block_on(world.modules.traces.traces.active_traces())
        .unwrap()
        .into_iter()
        .map(|trace| to_pair(trace.computer))
        .collect();
    let passive = block_on(world.modules.traces.traces.passive_traces())
        .unwrap()
        .into_iter()
        .map(to_pair)
        .collect();

    (
        active,
        passive,
        u32::from(block_on(world.modules.traces.traces.strikes()).unwrap()),
    )
}

pub fn build_trace_script(account: &ServiceAccount) -> String {
    let home = "/home/".to_owned() + &account.user;

    format!(
        "shell = get_shell.connect_service(\"{}\", {}, \"{}\", \"{}\"); computer = shell.host_computer; computer.touch(\"{home}\", \"traced.txt\"); print computer.File(\"{home}/traced.txt\").delete",
        account.address, account.port, account.user, account.password
    )
}

pub async fn compare(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    account: &ServiceAccount,
) -> TraceState {
    let script = build_trace_script(account);
    let guilds = client
        .query_guilds(std::slice::from_ref(&snapshot.public_ip.clone()))
        .await
        .expect("the guilds are read");
    let expected_run = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let world = build_mirrored_world(user, snapshot, &guilds);
                let path = format!("/home/{user}/{PROGRAM_NAME}");
                let run = run_on_host_at(
                    &script,
                    world,
                    user,
                    true,
                    &path,
                    create_constant_clock_options(),
                );

                (run.terminal, run.error, collect_world_traces(&run.world))
            })
            .join()
            .expect("the intrinsics run")
    });
    let actual_outcomes = collect_game_outcomes(client, &[script.as_str()]).await;

    // The game ends a script's traces in a task of its own.
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;

    assert_success(&actual_outcomes);

    let traces = collect_game_traces(&client.query_traces().await.expect("the traces are read"));

    assert_eq!(
        actual_outcomes[0].output.as_deref().map(str::trim),
        Some(expected_run.0.trim())
    );
    assert_eq!(actual_outcomes[0].error, expected_run.1);
    assert_eq!(traces, expected_run.2);

    traces
}
