//! `Cargo.toml` and `package.json` can't read the constants, so they repeat them.

use std::path::{Path, PathBuf};
use std::process::Command;

use greybel_endpoints::REPOSITORY;
use serde_json::Value;

struct ManifestCheck {
    root: PathBuf,
    mismatches: Vec<String>,
    manifest_count: usize,
}

impl ManifestCheck {
    fn new() -> Self {
        Self {
            root: Path::new(env!("SCHEMAS"))
                .parent()
                .expect("schemas/ is in the repository")
                .to_owned(),
            mismatches: Vec::new(),
            manifest_count: 0,
        }
    }

    fn run(mut self) -> Self {
        let output = Command::new("git")
            .args(["ls-files", "-z", "--", "*Cargo.toml", "*package.json"])
            .current_dir(&self.root)
            .output()
            .expect("git lists the repository's files");

        assert!(output.status.success(), "git ls-files failed");

        let files = String::from_utf8(output.stdout).expect("the paths are UTF-8");

        for file in files.split('\0').filter(|file| !file.is_empty()) {
            let path = self.root.join(file);

            if file.ends_with("Cargo.toml") {
                self.check_cargo(&path);
            } else {
                self.check_package(&path);
            }
        }

        self
    }

    fn check_cargo(&mut self, path: &Path) {
        let text = std::fs::read_to_string(path).expect("Cargo.toml is readable");

        for line in text.lines() {
            for key in ["repository", "homepage"] {
                if let Some(value) = Self::read_toml_value(line, key) {
                    self.manifest_count += 1;
                    self.expect(path, key, value, value == REPOSITORY);
                }
            }
        }
    }

    fn check_package(&mut self, path: &Path) {
        let text = std::fs::read_to_string(path).expect("package.json is readable");
        let package: Value = serde_json::from_str(&text).expect("package.json is JSON");

        for key in ["repository", "homepage", "bugs"] {
            let value = match &package[key] {
                Value::String(value) => value,
                Value::Object(fields) => match fields.get("url") {
                    Some(Value::String(value)) => value,
                    _ => continue,
                },
                _ => continue,
            };

            self.manifest_count += 1;
            self.expect(path, key, value, Self::is_repository_address(value));
        }
    }

    fn expect(&mut self, path: &Path, key: &str, value: &str, is_match: bool) {
        if !is_match {
            let path = path.strip_prefix(&self.root).unwrap_or(path);

            self.mismatches
                .push(format!("{}: {key} = {value}", path.display()));
        }
    }

    fn is_repository_address(value: &str) -> bool {
        value
            .strip_prefix(REPOSITORY)
            .is_some_and(|tail| tail.is_empty() || tail == ".git" || tail.starts_with('/'))
    }

    fn read_toml_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
        line.strip_prefix(key)?
            .trim_start()
            .strip_prefix('=')?
            .trim()
            .strip_prefix('"')?
            .strip_suffix('"')
    }
}

#[test]
fn should_match_the_repository_of_every_manifest() {
    let check = ManifestCheck::new().run();

    assert!(
        check.manifest_count > 10,
        "found {} repository addresses",
        check.manifest_count
    );
    assert!(
        check.mismatches.is_empty(),
        "these addresses differ from schemas/endpoints:\n{}",
        check.mismatches.join("\n")
    );
}
