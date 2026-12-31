use greyhack_behaviour::{LogAction, TIME_SCALE, calculate_active_trace_seconds};
use greyhack_world_core::TraceKind;
use greyhack_world_guilds::GuildDraft;

use crate::support::traces_active::{BANK_SHARES, LEVEL_FIVE, create_bank_world};

#[tokio::test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "ActiveTraceSystem.StartActiveTrace converts positive trace seconds to integral time"
)]
async fn should_start_a_trace_that_lasts_per_bounce_and_experience() {
    let (world, _, _, exp, computer) = create_bank_world().await;
    let now = world.handle.time_seconds();

    let first_trace_flag = world
        .modules
        .traces
        .traces
        .trace_action(computer, 2, LogAction::Remove, 7)
        .await
        .unwrap();
    let repeat_trace_flag = world
        .modules
        .traces
        .traces
        .trace_action(computer, 2, LogAction::Remove, 7)
        .await
        .unwrap();
    let other_trace_flag = world
        .modules
        .traces
        .traces
        .trace_action(computer, 1, LogAction::Remove, 8)
        .await
        .unwrap();

    let traces = world.modules.traces.traces.active_traces().await.unwrap();

    assert!(first_trace_flag);
    assert!(!repeat_trace_flag);
    assert!(other_trace_flag);
    assert_eq!(traces.len(), 2);
    assert_eq!(
        traces[0].end_time,
        now + calculate_active_trace_seconds(2, exp).ceil() as u64 * TIME_SCALE
    );
}

#[tokio::test]
async fn should_not_trace_a_dead_or_fired_administrator_or_an_action_that_does_not_trigger() {
    let (world, network, address, _, computer) = create_bank_world().await;
    let no_trace_flag = world
        .modules
        .traces
        .traces
        .trace_action(computer, 1, LogAction::Open, 1)
        .await
        .unwrap();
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

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&address, &user)
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let trace_after_fire = world
        .modules
        .traces
        .traces
        .trace_action(computer, 1, LogAction::Remove, 2)
        .await
        .unwrap();

    assert!(!no_trace_flag);
    assert!(!trace_after_fire);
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
}

#[tokio::test]
async fn should_not_trace_the_member_of_a_guild_that_owns_the_company() {
    let (world, _, address, _, computer) = create_bank_world().await;

    world
        .modules
        .guilds
        .guilds
        .create_guild(&GuildDraft {
            name: "Owls".to_owned(),
            bank_account: "owls-bank".to_owned(),
            total_exp: LEVEL_FIVE,
            investment_perks: 1,
            admin_restore_perks: 0,
            is_player_member: true,
            is_player_owner: false,
        })
        .await
        .unwrap()
        .unwrap();

    let trace_before_shares = world
        .modules
        .traces
        .traces
        .trace_action(computer, 1, LogAction::Remove, 1)
        .await
        .unwrap();

    world
        .modules
        .guilds
        .guilds
        .set_company_shares(&address, "owls-bank", BANK_SHARES / 2)
        .await
        .unwrap();

    let trace_at_half_shares = world
        .modules
        .traces
        .traces
        .trace_action(computer, 1, LogAction::Remove, 2)
        .await
        .unwrap();

    world
        .modules
        .guilds
        .guilds
        .set_company_shares(&address, "owls-bank", BANK_SHARES)
        .await
        .unwrap();

    let trace_at_full_shares = world
        .modules
        .traces
        .traces
        .trace_action(computer, 1, LogAction::Remove, 3)
        .await
        .unwrap();
    let passive_trace_flag = world
        .modules
        .traces
        .traces
        .add_passive_trace(computer)
        .await
        .unwrap();

    assert!(trace_before_shares);
    assert!(trace_at_half_shares);
    assert!(!trace_at_full_shares);
    assert!(!passive_trace_flag);
    assert_eq!(
        world
            .modules
            .traces
            .traces
            .active_traces()
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "ActiveTraceSystem.StartActiveTrace converts positive trace seconds to integral time"
)]
async fn should_give_a_strike_when_an_active_trace_runs_out() {
    let (world, _, _, exp, computer) = create_bank_world().await;

    world
        .modules
        .traces
        .traces
        .trace_action(computer, 1, LogAction::Remove, 1)
        .await
        .unwrap();
    world.dispatch_events();

    world
        .tick(calculate_active_trace_seconds(1, exp).ceil() as u64 * TIME_SCALE)
        .await
        .unwrap();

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
            .any(|event| event.trace == TraceKind::Active && event.strikes == 1)
    );
    assert_eq!(world.modules.traces.traces.strikes().await.unwrap(), 1);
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
}

#[tokio::test]
async fn should_trace_a_deletion_only_on_the_computer_of_the_last_shell() {
    use greyhack_behaviour::{FileData, PermissionSet, ROOT_USER};
    use greyhack_world_core::{DeletionOrigin, NodeDraft};

    let (world, _, _, _, company) = create_bank_world().await;
    let player = world.handle.player();
    let root = world
        .modules
        .core
        .files
        .lookup
        .find_root(company)
        .await
        .unwrap()
        .unwrap();
    let create_file_draft = |name: &str| {
        NodeDraft::new_file(
            name,
            ROOT_USER,
            PermissionSet::parse("-rwxrwxrwx").unwrap(),
            FileData::from_text("x"),
        )
    };
    let elsewhere_node = world
        .modules
        .libraries
        .generator
        .add_full_node(&root, &create_file_draft("elsewhere"))
        .await
        .unwrap();
    let held_node = world
        .modules
        .libraries
        .generator
        .add_full_node(&root, &create_file_draft("held"))
        .await
        .unwrap();
    let create_deletion_origin = |last_shell| DeletionOrigin {
        prev_ip: "1.1.1.1",
        path: "/file",
        bounces: 1,
        terminal: 1,
        last_shell,
    };

    world
        .modules
        .core
        .files
        .scripts
        .delete_entry(&elsewhere_node, ROOT_USER, &create_deletion_origin(player))
        .await
        .unwrap()
        .unwrap();
    world.assembly.events.dispatch_async().await.unwrap();

    let trace_count_after_other_delete = world
        .modules
        .traces
        .traces
        .active_traces()
        .await
        .unwrap()
        .len();

    world
        .modules
        .core
        .files
        .scripts
        .delete_entry(&held_node, ROOT_USER, &create_deletion_origin(company))
        .await
        .unwrap()
        .unwrap();
    world.assembly.events.dispatch_async().await.unwrap();

    assert_eq!(trace_count_after_other_delete, 0);
    assert_eq!(
        world
            .modules
            .traces
            .traces
            .active_traces()
            .await
            .unwrap()
            .len(),
        1
    );
}
