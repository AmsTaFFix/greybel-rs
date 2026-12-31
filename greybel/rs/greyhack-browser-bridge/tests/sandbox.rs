use std::net::TcpListener;
use std::process::Command;

use greyhack_browser_bridge::renderer::Sandbox;

use crate::support::{PluginFolder, SandboxProbe};

#[test]
fn should_confine_the_renderer_to_its_folders() {
    if let Some(folders) = std::env::var_os(SandboxProbe::VARIABLE) {
        SandboxProbe::run(&std::env::split_paths(&folders).collect::<Vec<_>>());

        return;
    }

    let plugin = PluginFolder::create("sandbox-plugin");
    let outside = PluginFolder::create("sandbox-outside");
    let cache = PluginFolder::create("sandbox-cache");
    let listener = TcpListener::bind("127.0.0.1:0").expect("the listener binds");

    plugin.write("inside.txt", "inside");
    outside.write("secret.txt", "secret");

    let folders = std::env::join_paths([plugin.path(), outside.path(), cache.path()])
        .expect("the folders join");
    let output = Command::new(std::env::current_exe().expect("the test binary is known"))
        .args([
            "--exact",
            "sandbox::should_confine_the_renderer_to_its_folders",
            "--nocapture",
        ])
        .env(SandboxProbe::VARIABLE, folders)
        .env(
            SandboxProbe::ADDRESS_VARIABLE,
            listener
                .local_addr()
                .expect("the listener has an address")
                .to_string(),
        )
        .output()
        .expect("the probe runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let results = stdout
        .lines()
        .filter_map(|line| line.strip_prefix("probe "))
        .collect::<Vec<_>>();

    #[cfg(target_os = "linux")]
    let expectations = [
        "sandbox entered",
        "read plugin folder: allowed",
        "read other folder: denied",
        "write cache: allowed",
        "write plugin folder: denied",
        "connect: denied",
        "start program: denied",
        "signal parent: denied",
    ];
    #[cfg(not(target_os = "linux"))]
    let expectations = [
        "sandbox entered",
        "read plugin folder: allowed",
        "read other folder: denied",
        "write cache: allowed",
        "write plugin folder: denied",
        "connect: denied",
        "start program: denied",
    ];

    assert_eq!(
        results,
        expectations,
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn should_refuse_a_cache_symlink() {
    if let Some(folders) = std::env::var_os(SandboxProbe::CACHE_VARIABLE) {
        let folders = std::env::split_paths(&folders).collect::<Vec<_>>();
        let [plugin, cache] = folders.as_slice() else {
            panic!("the cache probe needs two paths");
        };
        let error = Sandbox::enter(plugin, cache).expect_err("a cache symlink is refused");

        println!("probe cache refused: {error}");

        return;
    }

    let plugin = PluginFolder::create("cache-symlink-plugin");
    let target = PluginFolder::create("cache-symlink-target");
    let cache = target.path().with_extension("link");

    std::os::unix::fs::symlink(target.path(), &cache).expect("the cache symlink is created");

    let folders = std::env::join_paths([plugin.path(), &cache]).expect("the folders join");
    let output = Command::new(std::env::current_exe().expect("the test binary is known"))
        .args([
            "--exact",
            "sandbox::should_refuse_a_cache_symlink",
            "--nocapture",
        ])
        .env(SandboxProbe::CACHE_VARIABLE, folders)
        .output()
        .expect("the cache probe runs");
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(output.status.success(), "{stdout}");
    assert!(
        stdout.contains("probe cache refused: the cache is a symbolic link"),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
