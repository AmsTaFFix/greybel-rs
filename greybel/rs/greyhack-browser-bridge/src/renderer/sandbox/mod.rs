//! The operating system's sandbox around the renderer: a page that exploits Ultralight gets no network and reads no
//! files outside the plugin folder and the system's libraries and fonts.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum SandboxError {
    #[error("{0}")]
    Refusal(String),
    #[error("the renderer is not in its AppContainer")]
    NoAppContainer,
    #[error("this operating system has no sandbox for the renderer")]
    NoMechanism,
}

pub struct Sandbox;

impl Sandbox {
    /// Restricts the entire process before Ultralight loads: reading the plugin folder `folder` and the system's
    /// libraries and fonts, and writing only `cache`, Ultralight's cache folder. Closes the files and sockets the
    /// game may have passed on, besides the standard streams, as the restrictions don't apply to open ones.
    pub fn enter(folder: &Path, cache: &Path) -> Result<(), SandboxError> {
        #[cfg(unix)]
        {
            Self::prepare_cache(cache)?;
            Self::close_extra_descriptors();
        }

        #[cfg(target_os = "macos")]
        return macos::enter(folder, cache);

        #[cfg(target_os = "linux")]
        return linux::enter(folder, cache);

        #[cfg(windows)]
        {
            let _ = (folder, cache);

            return windows::enter();
        }

        #[allow(unreachable_code)]
        {
            let _ = (folder, cache);

            Err(SandboxError::NoMechanism)
        }
    }

    /// Creates a private cache owned by this user. A cache symlink would authorize its target.
    #[cfg(unix)]
    fn prepare_cache(cache: &Path) -> Result<(), SandboxError> {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};

        if !cache.exists() {
            std::fs::create_dir_all(cache).map_err(|error| {
                SandboxError::Refusal(format!("cache {}: {error}", cache.display()))
            })?;
        }

        let metadata = std::fs::symlink_metadata(cache).map_err(|error| {
            SandboxError::Refusal(format!("cache {}: {error}", cache.display()))
        })?;

        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(SandboxError::Refusal(format!(
                "the cache is a symbolic link or not a directory: {}",
                cache.display()
            )));
        }

        if metadata.uid() != rustix::process::getuid().as_raw() {
            return Err(SandboxError::Refusal(format!(
                "the cache belongs to another user: {}",
                cache.display()
            )));
        }

        let mut permissions = metadata.permissions();

        permissions.set_mode(0o700);

        std::fs::set_permissions(cache, permissions)
            .map_err(|error| SandboxError::Refusal(format!("cache {}: {error}", cache.display())))
    }

    /// On Windows the bridge passes the renderer only its standard streams.
    #[cfg(unix)]
    #[allow(unsafe_code)]
    fn close_extra_descriptors() {
        let Ok(entries) = std::fs::read_dir("/dev/fd") else {
            return;
        };
        let descriptors = entries
            .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<i32>().ok())
            .filter(|descriptor| *descriptor > 2)
            .collect::<Vec<_>>();

        for descriptor in descriptors {
            // SAFETY: the descriptor is only borrowed to check that it is open; the listing's own descriptor is
            // already closed. Nothing in the process uses the inherited ones.
            unsafe {
                let file = rustix::fd::BorrowedFd::borrow_raw(descriptor);

                if rustix::io::fcntl_getfd(file).is_ok() {
                    rustix::io::close(descriptor);
                }
            }
        }
    }
}
