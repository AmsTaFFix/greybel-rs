use greybel_interpreter::{Native, Value, Vm};
use greyhack_behaviour::META_MAIL_COOLDOWN;

use crate::error::IntrinsicError;
use crate::game::client::object::{GameObject, Kind};
use crate::game::client::{object, stopwatch};
use crate::game::game;
use crate::protocol::ObjectId;

mod delete_all;
mod delete_mail;
mod fetch;
mod read;
mod send;
mod target;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    ("fetch", &fetch::fetch::NATIVE),
    ("read", &read::read::NATIVE),
    ("send", &send::send::NATIVE),
    ("delete", &delete_mail::delete_mail::NATIVE),
    ("delete_all", &delete_all::delete_all::NATIVE),
];

pub(super) use target::{MailTarget, resolve_account_after_cooldown, resolve_mail_target};

fn format_cooldown() -> String {
    format!(
        "MetaMail: Wait {} seconds before using mail again.",
        META_MAIL_COOLDOWN.as_secs()
    )
}

struct MetaMailWatch;

fn check_cooldown(vm: &mut Vm) -> Result<Option<Value>, IntrinsicError> {
    if stopwatch::elapsed_ms::<MetaMailWatch>(vm)
        .is_some_and(|elapsed| elapsed < META_MAIL_COOLDOWN.as_millis())
    {
        return Ok(Some(Value::from(format_cooldown())));
    }

    stopwatch::restart::<MetaMailWatch>(vm);

    let now = vm.clock().now();

    Ok((!game(vm)?.server.use_mail_cooldown(now)).then(|| Value::from(format_cooldown())))
}

pub(crate) fn create(vm: &mut Vm, id: ObjectId) -> Result<Value, IntrinsicError> {
    object::create_from_id(vm, Kind::MetaMail, GameObject::MetaMail, id)
}
