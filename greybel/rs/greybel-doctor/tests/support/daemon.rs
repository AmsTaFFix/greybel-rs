use std::sync::{Arc, Mutex};

use duplex_core::Protocol;
use greybel_daemon_server::protocol::client::Daemon;
use greybel_doctor::{
    DaemonDescription, DaemonHost, DaemonState, DoctorError, TaskPolicy, TaskSummary, UpdateResult,
};

pub const MAJOR: u16 = <Daemon as Protocol>::VERSION.major;

#[derive(Clone)]
pub struct FakeDaemonHost {
    description: Arc<Mutex<Option<DaemonDescription>>>,
    failure_state: Arc<Mutex<Option<DaemonState>>>,
}

impl FakeDaemonHost {
    pub fn new_absent() -> Self {
        Self {
            description: Arc::new(Mutex::new(None)),
            failure_state: Arc::new(Mutex::new(None)),
        }
    }

    pub fn with_failure_state(state: DaemonState) -> Self {
        Self {
            description: Arc::new(Mutex::new(None)),
            failure_state: Arc::new(Mutex::new(Some(state))),
        }
    }

    pub fn with_version(version: &str, majors: &[u16], tasks: &[&str]) -> Self {
        Self {
            description: Arc::new(Mutex::new(Some(DaemonDescription {
                version: version.to_owned(),
                pid: 1,
                daemon_majors: majors.to_vec(),
                tasks: (0_u64..)
                    .zip(tasks)
                    .map(|(id, title)| TaskSummary {
                        id,
                        title: (*title).to_owned(),
                    })
                    .collect(),
                toolchain_folder: None,
            }))),
            failure_state: Arc::new(Mutex::new(None)),
        }
    }
}

impl DaemonHost for FakeDaemonHost {
    fn port(&self) -> u16 {
        1
    }

    fn describe(&self) -> Result<DaemonState, String> {
        if let Some(state) = self.failure_state.lock().expect("the state").clone() {
            return Ok(state);
        }

        Ok(self
            .description
            .lock()
            .expect("the description")
            .clone()
            .map_or(DaemonState::Absent, DaemonState::Responsive))
    }

    fn stop(&self, pid: u32) -> Result<(), DoctorError> {
        let mut state = self.failure_state.lock().expect("the state");

        match *state {
            Some(
                DaemonState::Stuck { pid: state_pid } | DaemonState::ClosedPort { pid: state_pid },
            ) if state_pid == pid => {
                *state = None;

                Ok(())
            }
            _ => Err(DoctorError::Daemon(format!(
                "process {pid} doesn't have the run lock"
            ))),
        }
    }

    fn update(&self, version: &str, tasks: TaskPolicy) -> Result<UpdateResult, DoctorError> {
        let mut description = self.description.lock().expect("the description");
        let mut state = self.failure_state.lock().expect("the state");

        if let Some(DaemonState::OlderCore { .. }) = *state {
            *state = None;
            *description = Some(DaemonDescription {
                version: String::new(),
                pid: 1,
                daemon_majors: Vec::new(),
                tasks: Vec::new(),
                toolchain_folder: None,
            });
        }

        let current = description
            .as_mut()
            .ok_or_else(|| DoctorError::Daemon("no daemon runs".to_owned()))?;

        if !current.tasks.is_empty() && tasks == TaskPolicy::Retain {
            return Err(DoctorError::DaemonBusy(format!(
                "{} tasks run",
                current.tasks.len()
            )));
        }

        version.clone_into(&mut current.version);
        current.pid = 2;
        current.daemon_majors = vec![MAJOR];
        current.tasks.clear();

        Ok(UpdateResult {
            is_replacement: true,
            version: version.to_owned(),
            pid: 2,
        })
    }
}
