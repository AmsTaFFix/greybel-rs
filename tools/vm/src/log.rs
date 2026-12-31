use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const POLL_INTERVAL: Duration = Duration::from_millis(200);

/// Prints what the guest appends to a log in the shared folder while its script runs.
pub struct LogFollower {
    is_stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl LogFollower {
    pub fn spawn(path: PathBuf) -> Self {
        let is_stopped = Arc::new(AtomicBool::new(false));
        let thread = thread::spawn({
            let is_stopped = Arc::clone(&is_stopped);

            move || LogCursor::new(path).follow(&is_stopped)
        });

        Self {
            is_stopped,
            thread: Some(thread),
        }
    }

    /// Prints the log's remainder and stops.
    pub fn stop(mut self) {
        self.is_stopped.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

struct LogCursor {
    path: PathBuf,
    offset: u64,
}

impl LogCursor {
    fn new(path: PathBuf) -> Self {
        Self { path, offset: 0 }
    }

    fn follow(mut self, is_stopped: &AtomicBool) {
        loop {
            let is_last = is_stopped.load(Ordering::Acquire);

            self.print_new_content().ok();
            if is_last {
                return;
            }

            thread::sleep(POLL_INTERVAL);
        }
    }

    fn print_new_content(&mut self) -> io::Result<()> {
        let mut file = File::open(&self.path)?;
        let mut content = Vec::new();

        file.seek(SeekFrom::Start(self.offset))?;
        file.read_to_end(&mut content)?;
        self.offset += content.len() as u64;

        let mut stdout = io::stdout().lock();

        stdout.write_all(&content)?;

        stdout.flush()
    }
}
