#![allow(unsafe_code)]

use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;

use greyhack_browser_bridge::renderer::Sandbox;

/// The sandboxed side of `sandbox.rs`: enters the sandbox and prints what it could do.
pub struct SandboxProbe;

impl SandboxProbe {
    pub const ADDRESS_VARIABLE: &str = "GREYHACK_BROWSER_SANDBOX_PROBE_ADDRESS";
    /// The plugin folder and a cache symlink, joined like `PATH`.
    pub const CACHE_VARIABLE: &str = "GREYHACK_BROWSER_CACHE_SYMLINK_PROBE";
    /// The plugin folder, a folder outside it and the cache folder, joined like `PATH`.
    pub const VARIABLE: &str = "GREYHACK_BROWSER_SANDBOX_PROBE";

    pub fn run(folders: &[PathBuf]) {
        let [plugin, outside, cache] = folders else {
            panic!("the probe needs three folders");
        };

        match Sandbox::enter(plugin, cache) {
            Ok(()) => println!("probe sandbox entered"),
            Err(error) => {
                println!("probe sandbox failed: {error}");

                return;
            }
        }

        let address = std::env::var(Self::ADDRESS_VARIABLE).expect("the address is set");

        Self::report(
            "read plugin folder",
            std::fs::read(plugin.join("inside.txt")).is_ok(),
        );
        Self::report(
            "read other folder",
            std::fs::read(outside.join("secret.txt")).is_ok(),
        );
        Self::report(
            "write cache",
            std::fs::write(cache.join("written.txt"), "cache").is_ok(),
        );
        Self::report(
            "write plugin folder",
            std::fs::write(plugin.join("written.txt"), "plugin").is_ok(),
        );
        Self::report("connect", TcpStream::connect(address).is_ok());
        Self::report("start program", Self::start_program(Path::new("/bin/sh")));
        #[cfg(target_os = "linux")]
        Self::report("signal parent", Self::signal_parent());
    }

    #[cfg(target_os = "linux")]
    fn signal_parent() -> bool {
        // SAFETY: signal 0 checks the parent's existence without sending a signal.
        unsafe { libc::kill(libc::getppid(), 0) == 0 }
    }

    fn start_program(program: &Path) -> bool {
        Command::new(program)
            .args(["-c", "exit 0"])
            .status()
            .is_ok()
    }

    fn report(name: &str, success: bool) {
        println!(
            "probe {name}: {}",
            if success { "allowed" } else { "denied" }
        );
    }
}
