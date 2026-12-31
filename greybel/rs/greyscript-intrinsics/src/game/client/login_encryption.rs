use greybel_interpreter::{FromVm, Vm};

use super::game::Game;
use crate::error::IntrinsicError;

#[derive(Debug, Clone, Copy)]
pub(crate) struct LoginEncryption(bool);

impl LoginEncryption {
    pub(crate) fn is_active(self) -> bool {
        self.0
    }

    pub(crate) fn deny(self, intrinsic: &'static str) -> Result<(), IntrinsicError> {
        if self.0 {
            Err(IntrinsicError::LoginEncryption(intrinsic))
        } else {
            Ok(())
        }
    }

    pub(crate) fn deny_in(vm: &Vm, intrinsic: &'static str) -> Result<(), IntrinsicError> {
        Self::from_vm(vm).deny(intrinsic)
    }
}

impl FromVm for LoginEncryption {
    fn from_vm(vm: &Vm) -> Self {
        Self(
            vm.host_data::<Game>()
                .is_some_and(|game| game.login_encryption),
        )
    }
}
