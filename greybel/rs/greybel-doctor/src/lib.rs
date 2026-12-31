mod daemon;
mod data_folder;
mod doctor;
mod error;
mod game;
mod hook;
mod options;
#[cfg(feature = "program")]
mod program;
mod programs;
pub mod protocol;
mod release;
mod report;
mod runtime;
mod server;
mod toolchain;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    use ::greyhack_setup::schema as greyhack_setup;

    pub mod doctor;
    pub mod doctor_provider;
}

pub use daemon::{DaemonHost, DaemonState, LocalDaemonHost, TaskPolicy};
pub use data_folder::{DataFolder, DataFolderRole, DataFolderSource};
pub use doctor::Doctor;
pub use error::DoctorError;
pub use game::{DownloadSource, SetupSource};
pub use greybel_daemon_server::protocol::admin::{DaemonDescription, TaskSummary, UpdateResult};
pub use options::{DoctorOptions, HookPort};
#[cfg(feature = "program")]
pub use program::DoctorProgram;
pub use release::{ReleaseLookup, SelfUpdate};
pub use report::{Area, Check, CheckId, CheckState, DoctorReport, Fix, types as schema};
pub use server::{DoctorServer, ServerOptions};
