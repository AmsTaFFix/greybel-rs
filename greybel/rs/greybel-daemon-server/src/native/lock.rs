#![allow(unsafe_code)]

use std::fs::File;
use std::io::{self, Read as _, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// An OS file lock: `flock` on Unix, `LockFileEx` on Windows. The system releases it when its process ends, so a lock
/// is never stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockFile {
    path: PathBuf,
}

/// Dropping releases the lock without removing the file.
#[derive(Debug)]
pub struct LockGuard {
    file: File,
    path: PathBuf,
}

impl LockFile {
    const RETRY_INTERVAL: Duration = Duration::from_millis(50);

    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn try_acquire(&self) -> io::Result<Option<LockGuard>> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }

        loop {
            let file = Self::open(&self.path, true)?;

            if !Self::try_lock(&file)? {
                return Ok(None);
            }

            // The owner removes the file before it releases the lock, so a lock on a removed file is no lock.
            if Self::is_lock_of(&file, &self.path)? {
                return Ok(Some(LockGuard {
                    file,
                    path: self.path.clone(),
                }));
            }
        }
    }

    pub async fn acquire(&self, timeout: Duration) -> io::Result<Option<LockGuard>> {
        let deadline = Instant::now() + timeout;

        loop {
            if let Some(guard) = self.try_acquire()? {
                return Ok(Some(guard));
            }

            if Instant::now() >= deadline {
                return Ok(None);
            }

            tokio::time::sleep(Self::RETRY_INTERVAL).await;
        }
    }

    pub fn read_owner(&self) -> io::Result<Option<String>> {
        let mut file = match Self::open(&self.path, false) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };

        if Self::try_lock(&file)? {
            return Ok(None);
        }

        let mut text = String::new();

        file.read_to_string(&mut text)?;

        Ok(Some(text))
    }

    fn open(path: &Path, can_create: bool) -> io::Result<File> {
        let mut options = std::fs::OpenOptions::new();

        options
            .create(can_create)
            .truncate(false)
            .read(true)
            .write(true);

        // Without `FILE_SHARE_DELETE`, Windows refuses to remove the file while another handle has it open.
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt as _;

            use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

            options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
        }

        options.open(path)
    }

    #[cfg(unix)]
    fn try_lock(file: &File) -> io::Result<bool> {
        match file.try_lock() {
            Ok(()) => Ok(true),
            Err(std::fs::TryLockError::WouldBlock) => Ok(false),
            Err(std::fs::TryLockError::Error(error)) => Err(error),
        }
    }

    /// Locks a byte far past the file's text, as Windows' locks also refuse reads of the bytes they cover.
    #[cfg(windows)]
    fn try_lock(file: &File) -> io::Result<bool> {
        use std::os::windows::io::AsRawHandle as _;

        use windows_sys::Win32::Foundation::{ERROR_IO_PENDING, ERROR_LOCK_VIOLATION, HANDLE};
        use windows_sys::Win32::Storage::FileSystem::{
            LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY, LockFileEx,
        };
        use windows_sys::Win32::System::IO::OVERLAPPED;

        const LOCK_OFFSET_HIGH: u32 = 0x4000_0000;

        // SAFETY: `OVERLAPPED` is plain data, for which zero is valid.
        let mut lock_range: OVERLAPPED = unsafe { std::mem::zeroed() };

        lock_range.Anonymous.Anonymous.OffsetHigh = LOCK_OFFSET_HIGH;

        // SAFETY: the file handle is open, and the call is synchronous, so `lock_range` outlives it.
        let status = unsafe {
            LockFileEx(
                file.as_raw_handle() as HANDLE,
                LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
                0,
                1,
                0,
                &raw mut lock_range,
            )
        };

        if status != 0 {
            return Ok(true);
        }

        let error = io::Error::last_os_error();

        match error
            .raw_os_error()
            .and_then(|code| u32::try_from(code).ok())
        {
            Some(ERROR_LOCK_VIOLATION | ERROR_IO_PENDING) => Ok(false),
            _ => Err(error),
        }
    }

    #[cfg(unix)]
    fn is_lock_of(file: &File, path: &Path) -> io::Result<bool> {
        use std::os::unix::fs::MetadataExt as _;

        let file_metadata = file.metadata()?;

        match std::fs::metadata(path) {
            Ok(path_metadata) => Ok(file_metadata.dev() == path_metadata.dev()
                && file_metadata.ino() == path_metadata.ino()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Windows cannot remove a file while a handle is open.
    #[cfg(windows)]
    #[expect(clippy::unnecessary_wraps, reason = "matches the Unix check")]
    fn is_lock_of(_file: &File, _path: &Path) -> io::Result<bool> {
        Ok(true)
    }
}

impl LockGuard {
    pub fn write(&mut self, text: &str) -> io::Result<()> {
        self.file.set_len(0)?;
        self.file.rewind()?;
        self.file.write_all(text.as_bytes())?;

        self.file.flush()
    }

    /// `ERROR_SHARING_VIOLATION` is ignored because Windows cannot remove a file while another handle has it open.
    pub fn remove(self) -> io::Result<()> {
        let Self { file, path } = self;

        #[cfg(unix)]
        let result = std::fs::remove_file(&path);

        drop(file);

        #[cfg(windows)]
        let result = match std::fs::remove_file(&path) {
            Err(error)
                if error.raw_os_error()
                    == Some(
                        windows_sys::Win32::Foundation::ERROR_SHARING_VIOLATION.cast_signed(),
                    ) =>
            {
                Ok(())
            }
            result => result,
        };

        match result {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}
