use greyhack_behaviour::{LogAction, PASSIVE_NEXT_ADMIN_MS, TIME_SCALE};
use greyhack_world_core::{LogWrite, TraceKind};

use crate::support::traces_active::create_bank_world;

#[tokio::test]
async fn should_start_a_passive_trace_instead_when_the_program_ends() {
    let (world, _, _, _, computer) = create_bank_world().await;

    world
        .modules
        .traces
        .traces
        .trace_action(computer, 1, LogAction::Remove, 1)
        .await
        .unwrap();

    world
        .modules
        .traces
        .traces
        .cancel_active_traces(&[1])
        .await
        .unwrap();

    assert!(
        world
            .modules
            .traces
            .traces
            .active_traces()
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        world.modules.traces.traces.passive_traces().await.unwrap(),
        [computer]
    );
    assert_eq!(world.modules.traces.traces.strikes().await.unwrap(), 0);
}

#[tokio::test]
async fn should_forget_a_passive_trace_of_a_computer_without_a_log() {
    let (world, _, _, _, computer) = create_bank_world().await;

    world
        .modules
        .traces
        .traces
        .add_passive_trace(computer)
        .await
        .unwrap();

    world
        .tick(PASSIVE_NEXT_ADMIN_MS / 1000 * TIME_SCALE + 1)
        .await
        .unwrap();

    assert!(
        world
            .modules
            .traces
            .traces
            .passive_traces()
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(world.modules.traces.traces.strikes().await.unwrap(), 0);
}

#[tokio::test]
async fn should_follow_a_passive_trace_back_to_the_player_and_renew_their_token() {
    let (world, _, address, _, computer) = create_bank_world().await;
    let player = world.handle.player();
    let player_ip = world
        .modules
        .core
        .networks
        .topology
        .read_public_ip(player)
        .await
        .unwrap();
    let local_ip = world
        .modules
        .core
        .networks
        .topology
        .find_computer(player)
        .await
        .unwrap()
        .unwrap()
        .local_ip;
    let player_router = world
        .modules
        .core
        .networks
        .routers
        .find_router_at(&player_ip)
        .await
        .unwrap()
        .unwrap();
    let token_before = world
        .modules
        .traces
        .traces
        .player_token_trace()
        .await
        .unwrap();

    world
        .modules
        .core
        .computers
        .logs
        .write_log(
            computer,
            &LogWrite {
                action: LogAction::Remove,
                ip: &player_ip,
                port: 0,
                file: "/x",
                bounce_ip: "",
            },
        )
        .await
        .unwrap();
    world
        .modules
        .core
        .computers
        .logs
        .write_log(
            player_router.id.computer(),
            &LogWrite {
                action: LogAction::Bounce,
                ip: &local_ip,
                port: 0,
                file: "",
                bounce_ip: &address,
            },
        )
        .await
        .unwrap();
    world
        .modules
        .traces
        .traces
        .add_passive_trace(computer)
        .await
        .unwrap();
    world.dispatch_events();

    for _ in 0..200 {
        world.tick(60).await.unwrap();
    }

    assert_eq!(world.modules.traces.traces.strikes().await.unwrap(), 1);
    assert_ne!(
        world
            .modules
            .traces
            .traces
            .player_token_trace()
            .await
            .unwrap(),
        token_before
    );
    assert!(
        world
            .modules
            .traces
            .traces
            .passive_traces()
            .await
            .unwrap()
            .is_empty()
    );

    let strikes = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));

    world.assembly.events.subscribe({
        let strikes = strikes.clone();

        move |event: &greyhack_world_traces::StrikeEvent| strikes.borrow_mut().push(*event)
    });
    world.dispatch_events();
    assert!(
        strikes
            .borrow()
            .iter()
            .any(|event| event.trace == TraceKind::Passive)
    );
}
