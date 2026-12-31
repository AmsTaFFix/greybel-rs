use std::ops::ControlFlow;

use greybel_interpreter::{Value, Vm};

use super::check_cooldown;
use crate::error::IntrinsicError;
use crate::game::client::check::{Proceed, stop};
use crate::game::client::receiver::resolve_receiver;
use crate::game::client::{object, receiver};
use crate::protocol::ObjectId;

enum MailIds {
    NonList,
    InvalidId,
    ValidIds(Vec<String>),
}

fn parse_mail_ids(vm: &Vm, ids: &Value) -> MailIds {
    let Value::List(list) = ids else {
        return MailIds::NonList;
    };

    list.items(vm.heap())
        .iter()
        .map(|id| id.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
        .map_or(MailIds::InvalidId, MailIds::ValidIds)
}

pub(in crate::game::classes) fn resolve_account_after_cooldown(
    vm: &mut Vm,
    this: &Value,
) -> Result<Proceed<ObjectId>, IntrinsicError> {
    if let Some(refusal) = check_cooldown(vm)? {
        return Ok(stop(refusal));
    }

    Ok(
        match resolve_receiver::<receiver::MetaMail>(vm, this)?.map(|mail| mail.reference()) {
            Some(mail) => ControlFlow::Continue(mail),
            None => stop(Value::Null),
        },
    )
}

pub(in crate::game::classes) struct MailTarget {
    pub(super) mail: ObjectId,
    pub(super) mail_ids: Option<Vec<String>>,
}

pub(in crate::game::classes) fn resolve_mail_target(
    vm: &mut Vm,
    this: &Value,
    ids: &Value,
) -> Result<Proceed<MailTarget>, IntrinsicError> {
    if !object::is_game_map(vm, this) {
        return Ok(stop(Value::Null));
    }

    let mail_ids = match parse_mail_ids(vm, ids) {
        MailIds::NonList => return Ok(stop(Value::Null)),
        MailIds::InvalidId => None,
        MailIds::ValidIds(ids) => Some(ids),
    };

    Ok(match resolve_account_after_cooldown(vm, this)? {
        ControlFlow::Continue(mail) => ControlFlow::Continue(MailTarget { mail, mail_ids }),
        ControlFlow::Break(output) => ControlFlow::Break(output),
    })
}
