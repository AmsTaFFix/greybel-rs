mod deployer;
mod failure;
#[cfg(feature = "game")]
mod hook;
mod line;
mod plan;
mod report;
mod schema;
mod script;
mod session;
mod target;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod deploy;
}

pub use deployer::{DeployStep, Deployer};
pub use failure::{DeployFailure, DeploySubject, TargetFailure};
#[cfg(feature = "game")]
pub use hook::HookTarget;
pub use line::{CommandBuffer, DeployLine, LineError};
pub use plan::{DeployCompilation, DeployFile, DeployPlan, SizeViolation};
pub use report::DeployReport;
pub use schema::{AssetHash, Command, Progress, Response};
pub use script::DeployScript;
pub use session::{DeployError, DeploySession};
pub use target::{DeployInput, DeployTarget};
