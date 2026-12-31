use greybel_deploy::DeployPlan;
#[cfg(feature = "game")]
use greybel_deploy::{Deployer, HookTarget};
#[cfg(feature = "game")]
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;
#[cfg(feature = "game")]
use greyhack_message_hook_client::{ClientOptions, HookConnection};

#[cfg(feature = "game")]
use crate::protocol::DeployStage;
use crate::protocol::{BuildFailure, DeployProgress, DeployReport, HookVersionNotice};

pub trait DeployObserver {
    fn handle_hook_version(&self, notice: &HookVersionNotice<'_>);

    fn handle_progress(&self, progress: &DeployProgress<'_>);
}

impl DeployObserver for () {
    fn handle_hook_version(&self, _notice: &HookVersionNotice<'_>) {}

    fn handle_progress(&self, _progress: &DeployProgress<'_>) {}
}

impl dyn DeployObserver + '_ {
    #[cfg(feature = "game")]
    pub(crate) async fn deploy(
        &self,
        port: u16,
        plan: DeployPlan,
    ) -> Result<DeployReport, BuildFailure> {
        let connection = HookConnection::open(ClientOptions::with_port(port)).await?;

        if let Some(version) = connection.version_mismatch() {
            self.handle_hook_version(&HookVersionNotice {
                version: version.to_owned().into(),
                target_version: PLUGIN_VERSION.into(),
            });
        }

        self.handle_progress(&DeployProgress {
            stage: DeployStage::Allocation,
            count: 0,
            total: 0,
            path: None,
            message: None,
            report: None,
        });

        let report = Deployer::deploy(plan, &HookTarget::new(connection.client()), |step| {
            if let Some(progress) = DeployProgress::from_step(step) {
                self.handle_progress(&progress);
            }
        })
        .await;

        connection.shutdown().await;

        Ok(DeployReport::from(&report?))
    }

    #[cfg(not(feature = "game"))]
    #[expect(
        clippy::unused_async,
        reason = "awaits the message hook with the feature `game`"
    )]
    pub(crate) async fn deploy(
        &self,
        port: u16,
        plan: DeployPlan,
    ) -> Result<DeployReport, BuildFailure> {
        let _ = (port, plan);

        Err(BuildFailure::Unavailable)
    }
}
