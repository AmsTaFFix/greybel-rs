use std::rc::Rc;

use duplex_scheduler::ManualClock;
use greybel_test_support::future::block_on;
use greyhack_world::World;
use greyhack_world_core::RouterId;
use greyhack_world_creation::NetworkOptions;

use super::network::format_literal;
use super::read_router;
use super::scripts::run_game_with_io;
use super::semantics::{PollStdin, create_world_with_player_router_at_origin};

pub fn create_world_with_networks() -> (World, RouterId, RouterId) {
    let world = create_world_with_player_router_at_origin();
    let add = |public_ip: &str, essid: &str, password: &str, x: f32| {
        block_on(
            world
                .modules
                .creation
                .network_generation
                .add_network(&NetworkOptions {
                    public_ip: Some(public_ip.to_owned()),
                    essid: Some(essid.to_owned()),
                    wifi_password: Some(password.to_owned()),
                    position: Some([x, 0.0]),
                    ..NetworkOptions::default()
                }),
        )
        .unwrap()
    };
    let alpha = add("8.8.8.8", "alpha", "pw-a", 0.1);
    let bravo = add("9.9.9.9", "bravo", "pw-b", 0.2);

    (world, alpha, bravo)
}

pub fn connect(world: &World, router: RouterId, password: &str) -> String {
    let router = read_router(world, router);

    format!(
        "print c.connect_wifi(\"wlan0\", {}, {}, {})",
        format_literal(router.bssid.as_deref().unwrap_or_default()),
        format_literal(router.essid.as_deref().unwrap_or_default()),
        format_literal(password),
    )
}

pub fn run(code: &str, world: World) -> (String, Option<String>, World) {
    let clock = Rc::new(ManualClock::advance_on_sleep());

    run_game_with_io(code, world, true, Rc::new(PollStdin), clock)
}
