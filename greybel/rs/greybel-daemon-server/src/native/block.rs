use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramBlock {
    program: PathBuf,
    cause: BlockCause,
    has_download_mark: bool,
    detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockCause {
    Gatekeeper,
    Antivirus,
    IntegrityPolicy,
    Policy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum System {
    MacOs,
    Windows,
    Other,
}

impl System {
    const CURRENT: Self = if cfg!(target_os = "macos") {
        Self::MacOs
    } else if cfg!(windows) {
        Self::Windows
    } else {
        Self::Other
    };
}

impl ProgramBlock {
    const EPERM: i32 = 1;
    /// Gatekeeper stops a blocked program before it runs and kills it once the user responds to its dialog.
    pub const GATEKEEPER_WINDOW: Duration = Duration::from_secs(60);
    /// `ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION`
    const INTEGRITY_POLICY_REFUSAL: i32 = 4551;
    /// `ERROR_ACCESS_DISABLED_BY_POLICY`
    const POLICY_REFUSAL: i32 = 1260;
    const SIGKILL: i32 = 9;
    /// `ERROR_VIRUS_INFECTED`
    const VIRUS: i32 = 225;
    /// `ERROR_VIRUS_DELETED`
    const VIRUS_REMOVAL: i32 = 226;

    #[must_use]
    pub fn from_spawn_error(program: &Path, error: &std::io::Error) -> Option<Self> {
        Self::classify_spawn_error(System::CURRENT, error.raw_os_error(), || {
            Self::has_download_mark(program)
        })
        .map(|(cause, has_download_mark)| Self {
            program: program.to_owned(),
            cause,
            has_download_mark,
            detail: error.to_string(),
        })
    }

    /// A program the system ended before it ran ends by `SIGKILL`.
    #[must_use]
    pub fn from_exit(program: &Path, status: ExitStatus, elapsed: Duration) -> Option<Self> {
        #[cfg(unix)]
        let signal = std::os::unix::process::ExitStatusExt::signal(&status);
        #[cfg(not(unix))]
        let signal = None;

        Self::classify_exit(System::CURRENT, signal, elapsed, || {
            Self::has_download_mark(program)
        })
        .map(|cause| Self {
            program: program.to_owned(),
            cause,
            has_download_mark: true,
            detail: format!("{status}"),
        })
    }

    /// A program that didn't respond within `timeout` while it carries macOS's download mark waits for Gatekeeper's
    /// dialog.
    #[must_use]
    pub fn from_unresponsiveness(program: &Path, timeout: Duration) -> Option<Self> {
        Self::classify_unresponsiveness(System::CURRENT, || Self::has_download_mark(program)).map(
            |cause| Self {
                program: program.to_owned(),
                cause,
                has_download_mark: true,
                detail: format!("it didn't respond within {} s", timeout.as_secs()),
            },
        )
    }

    #[must_use]
    pub fn describe_spawn_error(program: &Path, error: &std::io::Error) -> String {
        match Self::from_spawn_error(program, error) {
            Some(block) => block.to_string(),
            None if error.kind() == std::io::ErrorKind::NotFound => {
                format!("{error}{}", Self::absence_hint())
            }
            None => error.to_string(),
        }
    }

    #[must_use]
    pub fn absence_hint() -> &'static str {
        Self::find_absence_hint(System::CURRENT)
    }

    #[must_use]
    pub fn unblock_command(folder: &Path) -> Option<String> {
        Self::create_unblock_command(System::CURRENT, &folder.display().to_string())
    }

    /// macOS's quarantine attribute or Windows' `Zone.Identifier` stream, which downloaded files carry.
    #[must_use]
    pub fn has_download_mark(program: &Path) -> bool {
        #[cfg(target_os = "macos")]
        {
            let mut value = [0_u8; 256];

            match rustix::fs::getxattr(program, "com.apple.quarantine", &mut value[..]) {
                Ok(_) => true,
                Err(error) => error == rustix::io::Errno::RANGE,
            }
        }

        #[cfg(windows)]
        {
            let mut stream = program.as_os_str().to_owned();

            stream.push(":Zone.Identifier");

            Path::new(&stream).is_file()
        }

        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let _ = program;

            false
        }
    }

    #[must_use]
    pub const fn cause(&self) -> BlockCause {
        self.cause
    }

    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    fn classify_spawn_error(
        system: System,
        code: Option<i32>,
        has_download_mark: impl FnOnce() -> bool,
    ) -> Option<(BlockCause, bool)> {
        let cause = match (system, code?) {
            (System::MacOs, Self::EPERM) => BlockCause::Gatekeeper,
            (System::Windows, Self::VIRUS | Self::VIRUS_REMOVAL) => BlockCause::Antivirus,
            (System::Windows, Self::INTEGRITY_POLICY_REFUSAL) => BlockCause::IntegrityPolicy,
            (System::Windows, Self::POLICY_REFUSAL) => BlockCause::Policy,
            _ => return None,
        };

        let has_download_mark = has_download_mark();

        // Gatekeeper refuses only downloaded programs.
        (cause != BlockCause::Gatekeeper || has_download_mark).then_some((cause, has_download_mark))
    }

    fn classify_exit(
        system: System,
        signal: Option<i32>,
        elapsed: Duration,
        has_download_mark: impl FnOnce() -> bool,
    ) -> Option<BlockCause> {
        (system == System::MacOs
            && signal == Some(Self::SIGKILL)
            && elapsed <= Self::GATEKEEPER_WINDOW
            && has_download_mark())
        .then_some(BlockCause::Gatekeeper)
    }

    fn classify_unresponsiveness(
        system: System,
        has_download_mark: impl FnOnce() -> bool,
    ) -> Option<BlockCause> {
        (system == System::MacOs && has_download_mark()).then_some(BlockCause::Gatekeeper)
    }

    const fn find_absence_hint(system: System) -> &'static str {
        match system {
            System::Windows => {
                "; antivirus software such as Microsoft Defender may have removed it, see Windows Security › Virus & \
                 threat protection › Protection history"
            }
            System::MacOs | System::Other => "",
        }
    }

    fn create_unblock_command(system: System, folder: &str) -> Option<String> {
        match system {
            System::MacOs => Some(format!("xattr -dr com.apple.quarantine \"{folder}\"")),
            System::Windows => Some(format!("Get-ChildItem \"{folder}\" | Unblock-File")),
            System::Other => None,
        }
    }

    fn name(&self) -> String {
        self.program.file_stem().map_or_else(
            || self.program.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    fn folder(&self) -> String {
        self.program
            .parent()
            .unwrap_or(&self.program)
            .display()
            .to_string()
    }
}

impl fmt::Display for ProgramBlock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.name();
        let folder = self.folder();

        match self.cause {
            BlockCause::Gatekeeper => write!(
                formatter,
                "macOS blocked {name} because it was downloaded from the internet and isn't notarized. Allow it under \
                 System Settings › Privacy & Security, or remove the download mark: {}",
                Self::create_unblock_command(System::MacOs, &folder).unwrap_or_default()
            )?,
            BlockCause::Antivirus => write!(
                formatter,
                "Microsoft Defender or another antivirus program blocked {name}. Greybel's programs aren't signed yet, \
                 which can cause false reports: check Windows Security › Virus & threat protection › Protection \
                 history, allow it there if you trust it, and report the false positive at \
                 https://www.microsoft.com/wdsi/filesubmission"
            )?,
            BlockCause::IntegrityPolicy => write!(
                formatter,
                "Smart App Control or an App Control policy blocked {name} because it isn't signed. Turn Smart App \
                 Control off under Windows Security › App & browser control › Smart App Control settings, or ask your \
                 administrator to allow \"{folder}\""
            )?,
            BlockCause::Policy => write!(
                formatter,
                "A Windows policy (AppLocker or a software restriction policy) blocked {name}. Ask your administrator \
                 to allow the programs in \"{folder}\""
            )?,
        }

        if self.has_download_mark && self.cause != BlockCause::Gatekeeper {
            write!(
                formatter,
                ". The files carry the download mark; remove it in PowerShell: {}",
                Self::create_unblock_command(System::Windows, &folder).unwrap_or_default()
            )?;
        }

        write!(formatter, " ({})", self.detail)
    }
}

#[cfg(test)]
#[path = "tests/block.rs"]
mod tests;
