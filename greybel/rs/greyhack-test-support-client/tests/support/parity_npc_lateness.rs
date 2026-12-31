use greybel_test_support::future::block_on;
use greyhack_behaviour::parse_date;
use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::NetworkSnapshot;
use greyhack_world::World;
use greyhack_world_npcs::Npc;

#[derive(Debug, PartialEq, Eq)]
pub struct Observation {
    pub late_until: Option<u64>,
    pub late_strikes: u8,
    pub is_alarm_modified: bool,
    pub is_alarm_deleted: bool,
    pub is_fired: bool,
}

pub struct Alarm {
    pub hour: i64,
    pub minute: i64,
    pub is_deleted: bool,
}

pub fn observe_game(snapshot: &NetworkSnapshot, user: &str) -> Observation {
    let npc = snapshot
        .npcs
        .iter()
        .find(|npc| npc.user == user)
        .expect("the game's NPC");

    Observation {
        late_until: npc.late_until.as_deref().map(parse_date),
        late_strikes: npc.late_strikes,
        is_alarm_modified: npc.is_alarm_modified,
        is_alarm_deleted: npc.is_alarm_deleted,
        is_fired: npc.is_fired,
    }
}

fn find_npc(world: &World, public_ip: &str, user: &str) -> Npc {
    let router = block_on(
        world
            .modules
            .core
            .networks
            .routers
            .find_router_at(public_ip),
    )
    .expect("the router is read")
    .expect("the NPC's network");

    block_on(world.modules.npcs.npcs.npc_in_network(router.network, user))
        .expect("the NPC is read")
        .expect("the world's NPC")
}

pub fn observe_world(world: &World, public_ip: &str, user: &str) -> Observation {
    let npc = find_npc(world, public_ip, user);

    Observation {
        late_until: npc.late_until,
        late_strikes: npc.late_strikes,
        is_alarm_modified: npc.alarm.is_modified,
        is_alarm_deleted: npc.alarm.is_deleted,
        is_fired: npc.is_fired,
    }
}

pub async fn set_alarm(
    client: &TestClient,
    world: &World,
    public_ip: &str,
    user: &str,
    alarm: &Alarm,
) {
    client
        .set_phone_alarm(public_ip, user, alarm.hour, alarm.minute, alarm.is_deleted)
        .await
        .expect("the game's alarm is set");

    // Like the game's fixture, sets the alarm without the smartphone the player's program needs.
    let mut npc = find_npc(world, public_ip, user);
    let now = world.handle.time_seconds();

    npc.alarm.set(
        u8::try_from(alarm.hour).expect("an alarm hour"),
        u8::try_from(alarm.minute).expect("an alarm minute"),
        alarm.is_deleted,
    );
    npc.set_late_to_work(now);
    block_on(world.modules.npcs.schedules.set_npc_alarm_state(
        npc.person,
        npc.alarm,
        npc.late_until,
        npc.late_strikes,
        npc.is_fired,
    ))
    .expect("the world's alarm is set");
    block_on(
        world.modules.npcs.switch.reschedule(
            npc.person,
            npc.schedule
                .find_next_switch(npc.forced_login_until, npc.late_until, now),
        ),
    )
    .expect("the world's NPC is rescheduled");
}

pub async fn advance_clock(client: &TestClient, world: &World, seconds: u64) {
    client
        .advance_clock(seconds)
        .await
        .expect("the game clock moves");
    block_on(world.tick(seconds)).expect("the world clock moves");
}
