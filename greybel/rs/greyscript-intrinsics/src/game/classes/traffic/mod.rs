use greybel_interpreter::{Native, Value, Vm};

use crate::error::IntrinsicError;
use crate::game::client::receiver::{self, find_method_receiver};
use crate::game::client::stopwatch;
use crate::protocol::{ObjectId, Outcome};
use crate::runtime::Handle;

mod camera_link_system;
mod get_credentials_info;
mod locate_vehicle;

pub(crate) const METHODS: &[(&str, &Native)] = &[
    (
        "camera_link_system",
        &camera_link_system::camera_link_system::NATIVE,
    ),
    ("locate_vehicle", &locate_vehicle::locate_vehicle::NATIVE),
    (
        "get_credentials_info",
        &get_credentials_info::get_credentials_info::NATIVE,
    ),
];

struct CameraWatch;

fn find_device(vm: &Vm, this: &Value, method: &str) -> Option<ObjectId> {
    find_method_receiver::<receiver::TrafficNet>(vm, this, method).map(Handle::reference)
}

fn is_throttled(vm: &mut Vm) -> bool {
    stopwatch::elapsed_ms::<CameraWatch>(vm).is_some_and(|ms| ms <= 1000)
}

fn throttle_camera(vm: &mut Vm) -> Result<(), Value> {
    if is_throttled(vm) {
        return Err("Error: Unable to use the camera at this time. Too many calls.".into());
    }

    stopwatch::restart::<CameraWatch>(vm);

    Ok(())
}

fn use_camera(
    vm: &mut Vm,
    intrinsic: &'static str,
    outcome: Outcome,
) -> Result<Value, IntrinsicError> {
    match outcome {
        Outcome::True => Ok(throttle_camera(vm).map_or_else(|error| error, |()| Value::TRUE)),
        outcome => outcome.into_value(intrinsic),
    }
}
