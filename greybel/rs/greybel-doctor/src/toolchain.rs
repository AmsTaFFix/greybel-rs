use greybel_toolchain::{ReleaseArchive, ToolchainName, ToolchainStore};

use crate::report::{Check, CheckId, CheckState, Fix};

pub struct ToolchainCheck<'a> {
    store: &'a ToolchainStore,
}

impl<'a> ToolchainCheck<'a> {
    const TITLE: &'static str = "Toolchain";

    pub const fn new(store: &'a ToolchainStore) -> Self {
        Self { store }
    }

    pub fn check(&self, version: Result<&str, &str>) -> Check {
        let folder = self.store.folder().display();
        let version = match version {
            Ok(version) => version,
            Err(error) => {
                return Check::new(
                    CheckId::Toolchain,
                    CheckState::Unknown,
                    Self::TITLE,
                    format!("The version to install in {folder} is unknown: {error}"),
                );
            }
        };
        let version_folder = self.store.resolve_folder(version);

        match self.store.find(version, None) {
            Ok(Some(toolchain)) => Check::new(
                CheckId::Toolchain,
                CheckState::Ok,
                Self::TITLE,
                format!(
                    "greybel {} is installed in {}.",
                    toolchain.version,
                    version_folder.display()
                ),
            ),
            Ok(None) => {
                let absent = self.store.find_absent_programs(version);
                let check = if absent.len() < ReleaseArchive::PROGRAMS.len() {
                    Check::new(
                        CheckId::Toolchain,
                        CheckState::Problem,
                        Self::TITLE,
                        format!(
                            "greybel {version} in {} lacks {}.",
                            version_folder.display(),
                            absent
                                .iter()
                                .filter_map(|program| program.file_name())
                                .map(|name| name.to_string_lossy())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    )
                } else {
                    Check::new(
                        CheckId::Toolchain,
                        CheckState::Warning,
                        Self::TITLE,
                        format!(
                            "greybel {version} isn't installed in {folder}, where greybel, VS Code and the daemon \
                             start its programs from."
                        ),
                    )
                };

                if ToolchainName::is_development(version) {
                    check.with_manual(format!(
                        "greybel {version} is a development build: run `{}` in its checkout.",
                        ToolchainName::BUILD_COMMAND
                    ))
                } else {
                    check.with_fix(Fix::InstallToolchain {
                        version: version.to_owned(),
                    })
                }
            }
            Err(error) => Check::new(
                CheckId::Toolchain,
                CheckState::Problem,
                Self::TITLE,
                error.to_string(),
            ),
        }
    }
}
