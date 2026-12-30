use std::path::{Path, PathBuf};

use duplex_channel::WeakChannel;
use duplex_tokio::LocalCaller;
use duplex_transport::Driver;
use greyhack_setup::{Platform, StatusReport};

use super::ServerOptions;
use super::game::GameSetup;
use crate::data_folder::DataFolder;
use crate::doctor::Doctor;
use crate::options::DoctorOptions;
use crate::protocol::{Checker, DoctorContext, DoctorFailure, GameChange, Progress};
use crate::report::{DoctorReport, Fix};

pub(super) struct DoctorWork<D: Driver> {
    options: ServerOptions,
    progress: LocalCaller<WeakChannel<Checker, D>>,
}

impl<D: Driver> DoctorWork<D> {
    pub(super) fn new(
        options: ServerOptions,
        progress: LocalCaller<WeakChannel<Checker, D>>,
    ) -> Self {
        Self { options, progress }
    }

    pub(super) fn check(&mut self, context: DoctorContext) -> Result<DoctorReport, DoctorFailure> {
        Ok(Doctor::new(self.create_options(context)?).check())
    }

    pub(super) fn apply_fix(
        &mut self,
        fix: &Fix,
        context: DoctorContext,
    ) -> Result<DoctorReport, DoctorFailure> {
        let refusal = match fix {
            Fix::UpdateDaemon { .. } => {
                Some("This doctor runs in the daemon, so it can't replace the daemon.")
            }
            Fix::StopDaemon { .. } => {
                Some("This doctor runs in the daemon, so it can't stop the daemon.")
            }
            Fix::UpdateGreybel { .. } => Some("These programs are updated with their editor."),
            _ => None,
        };

        if let Some(message) = refusal {
            return Err(DoctorFailure::Unavailable {
                message: message.to_owned(),
            });
        }

        let doctor = Doctor::new(self.create_options(context)?);

        doctor
            .apply(fix, crate::TaskPolicy::Retain, &mut |text| {
                self.report_progress(text)
            })
            .map_err(|error| DoctorFailure::Failure {
                message: error.to_string(),
            })?;

        Ok(doctor.check())
    }

    pub(super) fn describe_game(game: Option<&str>) -> Result<StatusReport, DoctorFailure> {
        GameSetup::describe(game.map(Path::new))
    }

    pub(super) fn change_game(
        &mut self,
        game: Option<&str>,
        change: &GameChange,
    ) -> Result<StatusReport, DoctorFailure> {
        GameSetup::change(game.map(Path::new), change, &mut |text| {
            self.report_progress(text);
        })
    }

    fn report_progress(&self, text: String) {
        let _ = self.progress.call_sync(move |channel| async move {
            if let Some(channel) = channel.upgrade() {
                let _ = channel.send(&Progress { text: text.into() });
            }
        });
    }

    fn create_options(&self, context: DoctorContext) -> Result<DoctorOptions, DoctorFailure> {
        let platform = Platform::detect().map_err(|error| DoctorFailure::Failure {
            message: error.to_string(),
        })?;
        let defaults = DoctorOptions::new(Some(&self.options.version), platform);
        let toolchain_folder = context
            .toolchain_folder
            .map_or(defaults.toolchain_folder.clone(), PathBuf::from);

        Ok(DoctorOptions {
            program_folder: Some(self.options.program_folder.clone()),
            can_update_greybel: false,
            data_folders: DataFolder::locate(&toolchain_folder),
            toolchain_folder,
            daemon_port: context.daemon_port,
            game: context.game.map(PathBuf::from),
            ..defaults
        })
    }
}
