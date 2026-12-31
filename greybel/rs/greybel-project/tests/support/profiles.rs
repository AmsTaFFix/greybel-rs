use greybel_documents::Uri;
use greybel_project::{OpenOptions, Project};

pub const PROFILES: &str = r#"{
    "build": { "obfuscation": false, "excludedNamespaces": ["a", "b"], "installer": { "maxChars": 1000 } },
    "run": { "seed": "base", "variables": { "values": { "A": "1", "B": "1" } } },
    "profiles": {
        "release": {
            "build": { "mode": "Uglify", "excludedNamespaces": ["c"], "installer": { "active": false } }
        },
        "ingame": { "extends": "release", "build": { "obfuscation": true } },
        "debug": { "run": { "seed": "debug", "variables": { "values": { "B": "2" } } } }
    }
}"#;

pub fn open_project(text: &str) -> Result<Project, String> {
    open_project_with_profile(text, None)
}

pub fn open_project_with_profile(text: &str, profile: Option<&str>) -> Result<Project, String> {
    let options = OpenOptions {
        folder: &Uri::file("/work"),
        profile,
        read: |uri: &Uri| (uri.slash_fs_path() == "/work/greybel.json").then(|| text.to_owned()),
    };

    Project::open(&Uri::file("/work/main.src"), options).map_err(|error| error.to_string())
}
