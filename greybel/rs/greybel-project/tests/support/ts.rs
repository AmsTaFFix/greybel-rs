use std::collections::BTreeMap;
use std::fmt::Write;

use greybel_documents::Uri;
use greybel_project::{LaunchTarget, OpenOptions, Project};
use serde_json::{Value, json};
use typecast_binary::Binary;
use typecast_core::{Codec, Encode};
use typecast_json::Json;

pub struct ProjectCase {
    pub name: &'static str,
    pub files: BTreeMap<&'static str, &'static str>,
    pub profile: Option<&'static str>,
}

impl ProjectCase {
    fn new(
        name: &'static str,
        files: &[(&'static str, &'static str)],
        profile: Option<&'static str>,
    ) -> Self {
        Self {
            name,
            files: files.iter().copied().collect(),
            profile,
        }
    }

    pub fn create_cases() -> Vec<Self> {
        let mut cases = Self::create_valid_cases();

        cases.extend(Self::create_invalid_cases());
        cases.extend(Self::create_path_cases());

        cases
    }

    fn create_valid_cases() -> Vec<Self> {
        vec![
            Self::new("without greybel.json", &[], None),
            Self::new("empty", &[("greybel.json", "{}")], None),
            Self::new(
                "with a schema address",
                &[("greybel.json", r#"{ "$schema": "./greybel.schema.json" }"#)],
                None,
            ),
            Self::new(
                "normalized extensions and output name",
                &[(
                    "greybel.json",
                    r#"{ "extensions": [".src", " gs ", ""], "build": { "outputName": " " } }"#,
                )],
                None,
            ),
            Self::new(
                "nested settings",
                &[(
                    "greybel.json",
                    r#"{
  "entries": ["main.src", "lib/tool.src"],
  "strictMode": true,
  "syntax": { "ternary": false, "classes": true },
  "diagnostics": { "unresolved-reference": "off", "deprecated": "error" },
  "format": { "indentation": "Whitespace" },
  "build": { "mode": "Beautify", "installer": { "maxChars": 1000 } },
  "run": { "seed": "s", "user": "Root", "lineLimits": { "textPerLine": 100 }, "keyReleaseDelay": 150 }
}"#,
                )],
                None,
            ),
            Self::new(
                "profile chain",
                &[(
                    "greybel.json",
                    r#"{
  "build": { "excludedNamespaces": ["a", "b"], "installer": { "active": false } },
  "run": { "params": ["x"] },
  "profiles": {
    "base": { "build": { "mode": "Uglify", "excludedNamespaces": ["c"] } },
    "release": { "extends": "base", "build": { "installer": { "maxChars": 5000 } }, "run": { "seed": "r" } }
  }
}"#,
                )],
                Some("release"),
            ),
            Self::new(
                "variables",
                &[
                    (
                        "greybel.json",
                        r#"{
  "build": { "variables": { "files": [".env", "missing.env"], "values": { "B": "values" } } },
  "run": { "variables": { "files": ["run.env"] } }
}"#,
                    ),
                    (".env", "# comment\nA=file\nB=file\n\nC\nD=\n E = spaced\n"),
                    ("run.env", "R=run\r\n"),
                ],
                None,
            ),
            Self::new(
                "asset bundle and pack",
                &[(
                    "greybel.json",
                    r#"{
  "build": {
    "assets": { "files": ["data/*.txt"], "exclude": ["data/old.txt"], "ingameFolder": "assets/game", "bundle": { "module": "src/gen/assets.src" } },
    "pack": [{ "files": ["art/*.png"], "palette": "art/palette.txt", "output": "game.pak", "module": "src/gen/art.src", "level": 9 }],
    "variables": { "values": { "RENDERER": "auto" } }
  },
  "run": { "variables": { "values": { "RENDERER": "auto" } } }
}"#,
                )],
                None,
            ),
        ]
    }

    fn create_path_cases() -> Vec<Self> {
        vec![
            Self::new(
                "entry with a backslash",
                &[("greybel.json", r#"{ "entries": ["src\\main.src"] }"#)],
                None,
            ),
            Self::new(
                "output on a drive",
                &[("greybel.json", r#"{ "build": { "output": "D:/out" } }"#)],
                None,
            ),
            Self::new(
                "profile asset pattern with a backslash",
                &[(
                    "greybel.json",
                    r#"{ "profiles": { "a": { "build": { "assets": { "files": ["maps\\*.txt"] } } } } }"#,
                )],
                None,
            ),
            Self::new(
                "pack module with a backslash",
                &[(
                    "greybel.json",
                    r#"{ "build": { "pack": [{ "files": ["art/*.png"], "palette": "art/palette.txt", "output": "art.pak", "module": "src\\art.src" }] } }"#,
                )],
                None,
            ),
            Self::new(
                "pack palette on a drive",
                &[(
                    "greybel.json",
                    r#"{ "build": { "pack": [{ "files": ["art/*.png"], "palette": "C:/art/palette.txt", "output": "art.pak", "module": "src/art.src" }] } }"#,
                )],
                None,
            ),
            Self::new(
                "bundle module with a backslash",
                &[(
                    "greybel.json",
                    r#"{ "build": { "assets": { "bundle": { "module": "src\\bundle.src" } } } }"#,
                )],
                None,
            ),
        ]
    }

    fn create_invalid_cases() -> Vec<Self> {
        vec![
            Self::new(
                "unknown setting",
                &[("greybel.json", r#"{ "build": { "installers": {} } }"#)],
                None,
            ),
            Self::new(
                "wrong type",
                &[("greybel.json", r#"{ "run": { "memoryLimit": "1" } }"#)],
                None,
            ),
            Self::new(
                "unknown variant",
                &[("greybel.json", r#"{ "build": { "mode": "uglify" } }"#)],
                None,
            ),
            Self::new(
                "zero text per line",
                &[(
                    "greybel.json",
                    r#"{ "run": { "lineLimits": { "textPerLine": 0 } } }"#,
                )],
                None,
            ),
            Self::new(
                "unknown diagnostic code",
                &[(
                    "greybel.json",
                    r#"{ "diagnostics": { "not-a-code": "error" } }"#,
                )],
                None,
            ),
            Self::new(
                "installer length below its minimum",
                &[(
                    "greybel.json",
                    r#"{ "build": { "installer": { "maxChars": 500 } } }"#,
                )],
                None,
            ),
            Self::new(
                "profile setting above its maximum",
                &[(
                    "greybel.json",
                    r#"{ "profiles": { "a": { "build": { "installer": { "maxChars": 200000 } } } } }"#,
                )],
                None,
            ),
            Self::new(
                "profile line limits with only textPerLine",
                &[(
                    "greybel.json",
                    r#"{ "profiles": { "a": { "run": { "lineLimits": { "textPerLine": 100 } } } } }"#,
                )],
                Some("a"),
            ),
            Self::new(
                "zero memory limit",
                &[("greybel.json", r#"{ "run": { "memoryLimit": 0 } }"#)],
                None,
            ),
            Self::new(
                "unknown syntax feature",
                &[(
                    "greybel.json",
                    r#"{ "syntax": { "not-a-feature": false } }"#,
                )],
                None,
            ),
            Self::new("not JSON", &[("greybel.json", r#"{ "entries": [ }"#)], None),
            Self::new(
                "profile cycle",
                &[(
                    "greybel.json",
                    r#"{ "profiles": { "a": { "extends": "b" }, "b": { "extends": "a" } } }"#,
                )],
                None,
            ),
            Self::new(
                "invalid profile",
                &[(
                    "greybel.json",
                    r#"{ "profiles": { "a": { "build": { "mode": 1 } } } }"#,
                )],
                None,
            ),
            Self::new(
                "unknown profile",
                &[("greybel.json", "{}")],
                Some("missing"),
            ),
        ]
    }
}

pub fn read_case(case: &ProjectCase) -> Value {
    let folder = Uri::parse("file:///project/").expect("a URI");
    let read = |uri: &Uri| {
        uri.path()
            .strip_prefix("/project/")
            .and_then(|name| case.files.get(name))
            .map(|text| (*text).to_owned())
    };
    let document = folder.join_path(&["main.src"]).expect("a URI");
    let options = OpenOptions {
        folder: &folder,
        profile: case.profile,
        read,
    };
    let Ok(project) = Project::open(&document, options) else {
        return json!({ "error": true });
    };
    // Editors name their folder as the root even without greybel.json.
    let root = Some(project.folder.to_string().into());
    let mut build = project.build(std::slice::from_ref(&document), None);
    let mut launch = project.launch(&document, LaunchTarget::Simulation, false);

    build.root.clone_from(&root);
    launch.root = root;

    json!({
        "root": project.root.as_ref().map(ToString::to_string),
        "manifest": serde_json::from_slice::<Value>(
            &Json::to_bytes(&project.manifest).expect("a manifest encodes")
        )
        .expect("the JSON codec writes JSON"),
        "buildVariables": project.build_variables,
        "runVariables": project.run_variables,
        "build": write_hex(&build),
        "launch": write_hex(&launch),
    })
}

fn write_hex(message: &impl Encode<Binary>) -> String {
    Binary::to_bytes(message)
        .expect("a request encodes")
        .iter()
        .fold(String::new(), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");

            text
        })
}
