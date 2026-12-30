#![allow(dead_code)]

pub mod emit_output;
pub mod greybel;
pub mod greyscript;
pub mod name_table;
pub mod path_mapping;
pub mod shared_dependencies;
pub mod source_map;

use std::fmt::Write;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

use greybel_documents::Uri;
use greybel_transpiler::{
    BeautifyOptions, BuildMode, Indentation, Output, TranspileError, TranspileOptions,
};
use serde_json::Value;

const ENVIRONMENT: &[(&str, &str)] = &[("test", "\"foo\""), ("test2", "0.2"), ("TEST_ENV", "true")];

pub const BEAUTIFY_CUSTOM: BeautifyOptions = BeautifyOptions {
    retain_parentheses: true,
    indentation: Indentation::Spaces(10),
};

#[derive(Clone)]
pub struct Fixtures(PathBuf);

impl Fixtures {
    #[must_use]
    pub fn new(folder: &str) -> Self {
        Self(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests")
                .join("fixtures")
                .join(folder),
        )
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    #[must_use]
    pub fn options(&self, mode: BuildMode) -> TranspileOptions {
        let excluded_names =
            std::fs::read_to_string(self.0.join("excluded-names.txt")).expect("excluded names");

        TranspileOptions {
            mode,
            environment: ENVIRONMENT
                .iter()
                .map(|&(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            excluded_names: excluded_names.lines().map(str::to_owned).collect(),
            ..TranspileOptions::default()
        }
    }

    #[must_use]
    fn strip_fixture_path(&self, text: &str) -> String {
        let fixture = Uri::file(&self.0.to_string_lossy());

        text.replace(&format!("{}{MAIN_SEPARATOR}", fixture.label()), "")
            .replace(&format!("{}/", fixture.slash_label()), "")
            .replace(MAIN_SEPARATOR, "/")
    }

    fn write_section(
        &self,
        output: &mut String,
        title: &str,
        result: Result<String, TranspileError>,
    ) {
        let body = result.unwrap_or_else(|error| {
            format!("error: {}", self.strip_fixture_path(&error.to_string()))
        });

        writeln!(output, "=== {title}\n{body}").expect("writing to a String");
    }

    pub fn render_sections<T>(
        &self,
        cases: impl IntoIterator<Item = (impl AsRef<str>, T)>,
        mut run: impl FnMut(T) -> Result<String, TranspileError>,
    ) -> String {
        let mut output = String::new();

        for (title, case) in cases {
            self.write_section(&mut output, title.as_ref(), run(case));
        }

        output
    }

    #[must_use]
    pub fn format_outputs(&self, outputs: &[Output]) -> String {
        outputs
            .iter()
            .enumerate()
            .map(|(index, output)| match index {
                0 => output.code.clone(),
                _ => format!(
                    "--- {}\n{}",
                    self.strip_fixture_path(&output.target.label()),
                    output.code
                ),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

pub fn without_obfuscation(options: TranspileOptions) -> TranspileOptions {
    TranspileOptions {
        obfuscation: false,
        ..options
    }
}

pub fn extract_strings(value: &Value) -> Vec<Option<String>> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|item| item.as_str().map(str::to_owned))
        .collect()
}
