/// Exits the renderer when the game exits, also while a page's script blocks the main thread. On Windows the bridge's
/// job object does this.
pub struct ParentWatch;

impl ParentWatch {
    #[cfg(unix)]
    const INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);

    pub fn start() {
        #[cfg(target_os = "linux")]
        {
            let _ = rustix::process::set_parent_process_death_signal(Some(
                rustix::process::Signal::KILL,
            ));
        }

        #[cfg(unix)]
        {
            let parent = rustix::process::getppid();

            let _ = std::thread::Builder::new()
                .name("parent watch".to_owned())
                .spawn(move || {
                    loop {
                        std::thread::sleep(Self::INTERVAL);

                        if rustix::process::getppid() != parent {
                            std::process::exit(0);
                        }
                    }
                });
        }
    }
}
