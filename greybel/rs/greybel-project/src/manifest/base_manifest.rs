use serde_json::json;

use super::Manifest;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseManifest {
    entries: Vec<String>,
}

impl BaseManifest {
    #[must_use]
    pub fn new(entries: Vec<String>) -> Self {
        Self { entries }
    }

    #[must_use]
    pub fn detect_entry<'a>(files: impl IntoIterator<Item = &'a str>) -> Option<String> {
        let extensions = Manifest::default().source.extensions;
        let sources: Vec<&str> = files
            .into_iter()
            .filter(|file| {
                file.rsplit_once('.').is_some_and(|(stem, extension)| {
                    !stem.is_empty() && extensions.iter().any(|candidate| candidate == extension)
                })
            })
            .collect();

        extensions
            .iter()
            .map(|extension| format!("main.{extension}"))
            .find(|main| sources.contains(&main.as_str()))
            .or_else(|| match sources.as_slice() {
                [only] => Some((*only).to_owned()),
                _ => None,
            })
    }

    #[must_use]
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    #[must_use]
    pub fn manifest(&self) -> Manifest {
        Manifest {
            entries: self.entries.clone(),
            ..Manifest::default()
        }
    }

    #[must_use]
    pub fn text(&self) -> String {
        let value = json!({
            "entries": self.entries,
            "run": { "seed": Manifest::default().run.seed },
        });

        format!(
            "{}\n",
            serde_json::to_string_pretty(&value).expect("a JSON value serializes")
        )
    }
}
