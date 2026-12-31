use std::process::Command;

pub struct DependencyTree {
    dependencies: Vec<(String, Vec<String>)>,
}

impl DependencyTree {
    pub const PROGRAM_CRATES: &[&str] = &[
        "greybel-interpreter",
        "greyscript-intrinsics",
        "greybel-ms-intrinsics",
        "greyhack-world",
        "greyhack-world-operations",
        "turso",
    ];
    pub const PROTOCOL_CRATES: &[(&str, &[&str])] = &[
        ("greybel-daemon-server", &["protocol", "launch"]),
        ("greybel-runtime", &["protocol"]),
        ("greybel-builder", &["protocol"]),
    ];

    pub fn from_package(package: &str) -> Self {
        let output = Command::new(env!("CARGO"))
            .args(["tree", "--quiet", "--package", package, "--edges", "normal"])
            .args(["--prefix", "none", "--format", "{p}|{f}"])
            .args(["--color", "never"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("cargo tree runs");

        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );

        let dependencies = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let (package, features) = line.split_once('|')?;
                let name = package.split(' ').next()?.to_owned();
                // cargo tree appends `(*)` to a package it has already listed.
                let features = features
                    .trim_end()
                    .trim_end_matches("(*)")
                    .trim_end()
                    .split(',')
                    .filter(|feature| !feature.is_empty())
                    .map(str::to_owned)
                    .collect();

                Some((name, features))
            })
            .collect();

        Self { dependencies }
    }

    pub fn has(&self, name: &str) -> bool {
        self.dependencies
            .iter()
            .any(|(dependency, _)| dependency == name)
    }

    pub fn features_of(&self, name: &str) -> Vec<&str> {
        self.dependencies
            .iter()
            .filter(|(dependency, _)| dependency == name)
            .flat_map(|(_, features)| features.iter().map(String::as_str))
            .collect()
    }
}
