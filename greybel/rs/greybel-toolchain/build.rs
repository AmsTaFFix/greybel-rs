//! `GREYBEL_TARGET` names the build's archive in a release.

#[path = "src/name/rule.rs"]
#[allow(dead_code)]
mod rule;

use std::path::{Path, PathBuf};
use std::process::Command;

use rule::ToolchainName;

struct Checkout {
    folder: PathBuf,
}

impl Checkout {
    const RELEASE_VARIABLE: &'static str = "GREYBEL_RELEASE_BUILD";

    fn run_git(&self, arguments: &[&str]) -> Option<String> {
        let output = Command::new("git")
            .args(arguments)
            .current_dir(&self.folder)
            .output()
            .ok()?;
        let text = String::from_utf8(output.stdout).ok()?.trim().to_owned();

        (output.status.success() && !text.is_empty()).then_some(text)
    }

    fn read_release_version(manifest: &Path) -> String {
        std::fs::read_to_string(manifest)
            .expect("greybel-cli's Cargo.toml is readable")
            .lines()
            .find_map(|line| line.strip_prefix("version = \""))
            .and_then(|tail| tail.strip_suffix('"'))
            .expect("greybel-cli's Cargo.toml has a version")
            .to_owned()
    }

    fn is_release() -> bool {
        std::env::var_os(Self::RELEASE_VARIABLE).is_some_and(|value| !value.is_empty())
    }
}

fn main() {
    let target = std::env::var("TARGET").expect("Cargo sets TARGET");
    let checkout = Checkout {
        folder: PathBuf::from(
            std::env::var("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR"),
        ),
    };
    let manifest =
        PathBuf::from(std::env::var("APPS_RS").expect("`.cargo/config.toml` sets APPS_RS"))
            .join("greybel-cli")
            .join("Cargo.toml");
    let version = Checkout::read_release_version(&manifest);
    let branch = checkout.run_git(&["rev-parse", "--abbrev-ref", "HEAD"]);
    let commit = (branch.as_deref() == Some("HEAD"))
        .then(|| checkout.run_git(&["rev-parse", "--short", "HEAD"]))
        .flatten();
    let name = ToolchainName::from_build(
        Checkout::is_release().then_some(version.as_str()),
        branch.as_deref(),
        commit.as_deref(),
    );

    // A branch switch rewrites HEAD; a worktree's HEAD is outside its `.git` file.
    if let Some(head) =
        checkout.run_git(&["rev-parse", "--path-format=absolute", "--git-path", "HEAD"])
    {
        println!("cargo::rerun-if-changed={head}");
    }

    println!("cargo::rerun-if-changed={}", manifest.display());
    println!("cargo::rerun-if-env-changed={}", Checkout::RELEASE_VARIABLE);
    println!("cargo::rustc-env=GREYBEL_TARGET={target}");
    println!("cargo::rustc-env=GREYBEL_RELEASE_VERSION={version}");
    println!("cargo::rustc-env=GREYBEL_TOOLCHAIN_NAME={name}");
}
