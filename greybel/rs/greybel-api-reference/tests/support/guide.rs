use std::path::{Path, PathBuf};

use serde_json::Value;

pub struct Guide {
    pub introduction: Option<String>,
    pub chapters: Vec<(String, String)>,
}

impl Guide {
    pub fn read() -> Self {
        let file = resolve_folder().join("guide.json");
        let text = std::fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        let guide: Value = serde_json::from_str(&text).expect("guide.json is JSON");

        assert!(guide["title"].is_string(), "guide.json has a title");

        Self {
            introduction: guide["introduction"].as_str().map(read),
            chapters: guide["chapters"]
                .as_array()
                .expect("chapters is a list")
                .iter()
                .map(|file| {
                    let file = file.as_str().expect("a chapter is a file name");

                    (format_anchor(file), read(file))
                })
                .collect(),
        }
    }

    /// Chapter and `##` heading anchors in page form (`guide-values-lists`).
    pub fn anchors(&self) -> Vec<String> {
        let mut anchors = Vec::new();

        for (anchor, markdown) in &self.chapters {
            let mut is_code = false;

            anchors.push(anchor.clone());
            for line in markdown.lines() {
                if line.starts_with("```") {
                    is_code = !is_code;
                } else if let Some(heading) = line.strip_prefix("## ")
                    && !is_code
                {
                    anchors.push(format!("{anchor}-{}", format_slug(heading)));
                }
            }
        }

        anchors
    }

    pub fn markdown(&self) -> impl Iterator<Item = &String> {
        self.introduction
            .iter()
            .chain(self.chapters.iter().map(|(_, markdown)| markdown))
    }
}

fn resolve_folder() -> PathBuf {
    Path::new(env!("GREYBEL_TS")).join("greybel-api-reference-web/guide")
}

fn read(file: &str) -> String {
    let path = resolve_folder().join(file);

    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn format_anchor(file: &str) -> String {
    let name = Path::new(file).file_stem().expect("a file name");

    format!("guide-{}", name.to_string_lossy())
}

fn format_slug(heading: &str) -> String {
    heading
        .to_lowercase()
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
