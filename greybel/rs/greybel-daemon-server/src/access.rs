use std::io;
use std::path::PathBuf;

use greybel_data_manager::DataManager;

/// Only the user can read the token file, so other users of the machine can't make the daemon start programs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaemonAccess {
    pub port: u16,
    pub token_file: PathBuf,
}

impl DaemonAccess {
    pub const DEFAULT_PORT: u16 = crate::protocol::client::DEFAULT_PORT;
    const TOKEN_EXTENSION: &str = "token";

    #[must_use]
    pub fn from_port(port: u16) -> Self {
        Self {
            port,
            token_file: DataManager::locate_or_temporary()
                .daemon_folder()
                .join(format!("{port}.{}", Self::TOKEN_EXTENSION)),
        }
    }

    #[must_use]
    pub fn from_token_file(token_file: PathBuf) -> Option<Self> {
        if token_file.extension()? != Self::TOKEN_EXTENSION {
            return None;
        }

        let port = token_file.file_stem()?.to_str()?.parse().ok()?;

        Some(Self { port, token_file })
    }

    pub fn read_token(&self) -> io::Result<String> {
        std::fs::read_to_string(&self.token_file).map(|token| token.trim().to_owned())
    }

    #[must_use]
    pub fn log_path(&self) -> PathBuf {
        std::env::temp_dir().join(format!("greybel-daemon-{}.log", self.port))
    }

    #[cfg(all(feature = "program", not(target_family = "wasm")))]
    pub fn write_token(&self) -> io::Result<String> {
        use std::fmt::Write as _;

        let token = duplex_tokio::RandomBytes::generate()
            .iter()
            .chain(duplex_tokio::RandomBytes::generate().iter())
            .fold(String::with_capacity(64), |mut text, byte| {
                let _ = write!(text, "{byte:02x}");

                text
            });

        self.store_token(&token)?;

        Ok(token)
    }

    #[cfg(all(feature = "program", not(target_family = "wasm")))]
    pub fn store_token(&self, token: &str) -> io::Result<()> {
        if let Some(folder) = self.token_file.parent() {
            std::fs::create_dir_all(folder)?;
        }

        let temporary_path = self
            .token_file
            .with_extension(format!("token.{}", std::process::id()));

        Self::write_private_token(&temporary_path, token)?;

        std::fs::rename(&temporary_path, &self.token_file)
    }

    #[cfg(all(feature = "launch", not(target_family = "wasm")))]
    #[must_use]
    pub fn start_lock(&self) -> crate::LockFile {
        crate::LockFile::new(self.token_file.with_extension("start.lock"))
    }

    #[cfg(all(feature = "launch", not(target_family = "wasm")))]
    #[must_use]
    pub fn run_lock(&self) -> crate::LockFile {
        crate::LockFile::new(self.token_file.with_extension("run.lock"))
    }

    #[cfg(all(feature = "program", not(target_family = "wasm")))]
    pub fn remove_own_token(&self, token: &str) -> io::Result<()> {
        match self.read_token() {
            Ok(file_token) if file_token == token => std::fs::remove_file(&self.token_file),
            Ok(_) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    #[cfg(all(feature = "program", unix))]
    fn write_private_token(path: &std::path::Path, token: &str) -> io::Result<()> {
        use std::io::Write as _;
        use std::os::unix::fs::OpenOptionsExt;

        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?
            .write_all(token.as_bytes())
    }

    #[cfg(all(feature = "program", windows))]
    /// On Windows the data folder belongs to the user.
    fn write_private_token(path: &std::path::Path, token: &str) -> io::Result<()> {
        std::fs::write(path, token)
    }
}
