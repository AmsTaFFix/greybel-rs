use greybel_interpreter::{Native, Value, Vm};

use crate::game::client::object;
use crate::game::client::object::{GameObject, Kind};

mod accept_mission;
mod buy_exploit;
mod create_ctf_account;
mod create_ctf_event;
mod create_guild;
mod create_mail_account;
mod create_network;
mod create_program;
mod deposit;
mod exploit_shop;
mod grant_coins;
mod network;
mod networks;
mod rate_ctf_event;
mod register_password;
mod release_library_version;
mod report_exploit;
mod seed;
mod set_date;
mod snapshot;
mod sudo;
mod tick;
mod traffic_accident;
mod zero_day;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    ("seed", &seed::seed::NATIVE),
    ("snapshot", &snapshot::snapshot::NATIVE),
    ("tick", &tick::tick::NATIVE),
    (
        "traffic_accident",
        &traffic_accident::traffic_accident::NATIVE,
    ),
    ("set_date", &set_date::set_date::NATIVE),
    ("networks", &networks::networks::NATIVE),
    ("network", &network::network::NATIVE),
    ("create_network", &create_network::create_network::NATIVE),
    ("sudo", &sudo::sudo::NATIVE),
    ("create_program", &create_program::create_program::NATIVE),
    ("exploit_shop", &exploit_shop::exploit_shop::NATIVE),
    ("buy_exploit", &buy_exploit::buy_exploit::NATIVE),
    (
        "register_password",
        &register_password::register_password::NATIVE,
    ),
    (
        "create_mail_account",
        &create_mail_account::create_mail_account::NATIVE,
    ),
    (
        "create_ctf_account",
        &create_ctf_account::create_ctf_account::NATIVE,
    ),
    ("accept_mission", &accept_mission::accept_mission::NATIVE),
    ("deposit", &deposit::deposit::NATIVE),
    ("grant_coins", &grant_coins::grant_coins::NATIVE),
    (
        "create_ctf_event",
        &create_ctf_event::create_ctf_event::NATIVE,
    ),
    ("rate_ctf_event", &rate_ctf_event::rate_ctf_event::NATIVE),
    ("create_guild", &create_guild::create_guild::NATIVE),
    (
        "release_library_version",
        &release_library_version::release_library_version::NATIVE,
    ),
    ("report_exploit", &report_exploit::report_exploit::NATIVE),
    ("debug_offer", &zero_day::debug_offer::NATIVE),
    ("buy_debug_offer", &zero_day::buy_debug_offer::NATIVE),
    (
        "create_zero_day_chain",
        &zero_day::create_zero_day_chain::NATIVE,
    ),
    (
        "create_procedural_mission",
        &zero_day::create_procedural_mission::NATIVE,
    ),
    ("get_mail_account", &zero_day::get_mail_account::NATIVE),
    (
        "request_zero_day_mission",
        &zero_day::request_zero_day_mission::NATIVE,
    ),
    ("answer_zero_day", &zero_day::answer_zero_day::NATIVE),
    (
        "visit_zero_day_hack_shop",
        &zero_day::visit_zero_day_hack_shop::NATIVE,
    ),
];

pub(crate) fn create(vm: &mut Vm) -> Value {
    object::create(vm, Kind::Admin, GameObject::Admin)
}

pub(crate) fn is_admin(vm: &Vm, this: &Value, method: &str) -> bool {
    matches!(
        object::find_method_object(vm, this, method),
        Some(GameObject::Admin)
    )
}

#[allow(clippy::cast_precision_loss)]
fn to_number(value: u64) -> f64 {
    value as f64
}
