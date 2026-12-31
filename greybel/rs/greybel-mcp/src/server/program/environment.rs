use std::ops::Deref;
use std::rc::Rc;

use greybel_daemon_client::ProgramLauncher;
use greybel_runtime_client::RuntimeWorld;

use super::PackNoteLog;

#[derive(Clone, Debug)]
pub struct RuntimeEnvironment {
    pub launcher: ProgramLauncher,
    pub world: RuntimeWorld,
}

pub struct ServerRuntime {
    pub environment: RuntimeEnvironment,
    pub pack_notes: Rc<PackNoteLog>,
}

impl ServerRuntime {
    pub fn new(environment: RuntimeEnvironment) -> Self {
        Self {
            environment,
            pack_notes: Rc::default(),
        }
    }
}

impl Deref for ServerRuntime {
    type Target = RuntimeEnvironment;

    fn deref(&self) -> &RuntimeEnvironment {
        &self.environment
    }
}
