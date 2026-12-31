use greybel_interpreter::{Native, Value, Vm};

use crate::error::IntrinsicError;
use crate::game::client::object;
use crate::game::client::object::{GameObject, Kind};
use crate::game::client::receiver::{self, find_method_receiver};
use crate::protocol::ObjectId;
use crate::runtime::Handle;

mod get_creator_name;
mod get_description;
mod get_mail_content;
mod get_template;
mod player_success;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    ("get_description", &get_description::get_description::NATIVE),
    ("get_template", &get_template::get_template::NATIVE),
    ("player_success", &player_success::player_success::NATIVE),
    (
        "get_creator_name",
        &get_creator_name::get_creator_name::NATIVE,
    ),
    (
        "get_mail_content",
        &get_mail_content::get_mail_content::NATIVE,
    ),
];

pub(crate) fn create(vm: &mut Vm, id: ObjectId) -> Result<Value, IntrinsicError> {
    object::create_from_id(vm, Kind::Ctf, GameObject::Ctf, id)
}

fn find_ctf(vm: &Vm, this: &Value, method: &str) -> Option<ObjectId> {
    find_method_receiver::<receiver::Ctf>(vm, this, method).map(Handle::reference)
}
