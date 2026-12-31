use std::path::{Path, PathBuf};

use greybel_daemon_server::ProgramBlock;
use greybel_toolchain::{ReleaseArchive, ReleaseManifest};

use crate::report::{Check, CheckId, CheckState, Fix};

pub struct ProgramCheck<'a> {
    folder: &'a Path,
    toolchain_folder: &'a Path,
    version: &'a str,
}

impl<'a> ProgramCheck<'a> {
    pub const fn new(folder: &'a Path, toolchain_folder: &'a Path, version: &'a str) -> Self {
        Self {
            folder,
            toolchain_folder,
            version,
        }
    }

    pub fn check_blocks(&self) -> Check {
        let greybel = ReleaseArchive::resolve_program_path(self.folder, "greybel");
        let programs_with_mark: Vec<PathBuf> = std::iter::once(greybel)
            .chain(
                ReleaseArchive::PROGRAMS
                    .into_iter()
                    .map(|name| ReleaseArchive::resolve_program_path(self.toolchain_folder, name)),
            )
            .filter(|program| program.is_file() && ProgramBlock::has_download_mark(program))
            .collect();
        let commands: Vec<String> = [self.folder, self.toolchain_folder]
            .into_iter()
            .filter(|folder| {
                programs_with_mark
                    .iter()
                    .any(|program| program.parent() == Some(folder))
            })
            .filter_map(ProgramBlock::unblock_command)
            .collect();

        if commands.is_empty() {
            return Check::new(
                CheckId::ProgramBlock,
                CheckState::Ok,
                "Blocked programs",
                "No program carries the download mark.",
            );
        }

        Check::new(
            CheckId::ProgramBlock,
            CheckState::Warning,
            "Blocked programs",
            format!(
                "{} {} the download mark, so the system can block {}: Greybel's programs aren't signed yet.",
                Self::join_names(&programs_with_mark),
                if programs_with_mark.len() == 1 { "carries" } else { "carry" },
                if programs_with_mark.len() == 1 { "it" } else { "them" },
            ),
        )
        .with_manual(commands.join("; "))
    }

    pub fn check_release(&self, latest: &Result<ReleaseManifest, String>) -> Check {
        match latest {
            Ok(latest) if latest.is_newer_than(self.version) => Check::new(
                CheckId::Release,
                CheckState::Warning,
                "Release",
                format!(
                    "greybel {} is available; this is {}.",
                    latest.version, self.version
                ),
            )
            .with_fix(Fix::UpdateGreybel {
                version: latest.version.clone(),
            }),
            Ok(_) => Check::new(
                CheckId::Release,
                CheckState::Ok,
                "Release",
                format!("greybel {} is the newest release.", self.version),
            ),
            Err(error) => Check::new(
                CheckId::Release,
                CheckState::Unknown,
                "Release",
                format!("The newest release couldn't be read: {error}"),
            ),
        }
    }

    pub fn check_development(&self) -> Check {
        Check::new(
            CheckId::Release,
            CheckState::Ok,
            "Release",
            format!(
                "This is the development build {}, which updates by building its checkout, not from releases.",
                self.version
            ),
        )
    }

    fn join_names(programs: &[PathBuf]) -> String {
        programs
            .iter()
            .filter_map(|path| path.file_name())
            .map(|name| name.to_string_lossy())
            .collect::<Vec<_>>()
            .join(", ")
    }
}
