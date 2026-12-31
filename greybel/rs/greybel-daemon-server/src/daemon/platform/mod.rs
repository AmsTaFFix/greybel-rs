mod connection_policy;
mod launcher;
mod replacement;
mod toolchain;

pub use connection_policy::ConnectionPolicy;
use duplex_transport::Driver;
use futures_util::future::LocalBoxFuture;
pub use launcher::{ProgramEnd, ProgramInstance, ProgramLauncher, ProgramLocation, ServiceLink};
pub use replacement::{DaemonReplacement, UpdateTarget};
pub use toolchain::{ToolchainInstallMode, ToolchainProvider};

#[derive(Debug, Clone)]
pub struct UnavailableFeature {
    pub message: String,
}

impl UnavailableFeature {
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

pub trait Platform: 'static {
    type Driver: Driver;

    fn scheduler(&self) -> <Self::Driver as Driver>::Scheduler;

    /// Milliseconds since the Unix epoch.
    fn now(&self) -> u64;

    fn connection_policy(&self) -> &dyn ConnectionPolicy;

    fn launcher(&self) -> &dyn ProgramLauncher<Driver = Self::Driver>;

    fn toolchains(&self) -> Result<&dyn ToolchainProvider, UnavailableFeature> {
        Err(UnavailableFeature::new(
            "this daemon installs no toolchains",
        ))
    }

    fn replacement(&self) -> Result<&dyn DaemonReplacement, UnavailableFeature> {
        Err(UnavailableFeature::new("this daemon can't replace itself"))
    }

    fn close_listener(&self) -> LocalBoxFuture<'_, ()> {
        Box::pin(std::future::ready(()))
    }
}
