mod book;

use std::fmt::Write as _;

use book::{GuideBook, Section};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::Server;
use crate::server::request::{OptionalText, into_tool_contents};

#[derive(Debug, thiserror::Error)]
enum GuideError {
    #[error("The guide has no chapter \"{0}\"; guide_read without a chapter lists them.")]
    UnknownChapter(String),
    #[error(
        "The chapter \"{chapter}\" has no section \"{section}\"; read the chapter to see its sections."
    )]
    UnknownSection { chapter: String, section: String },
    #[error("No chapter has a section \"{0}\"; guide_search finds sections by their words.")]
    UnknownHeading(String),
    #[error("Several chapters have a section \"{section}\"; choose one with `chapter`: {}.", chapters.join(", "))]
    SectionChoice {
        section: String,
        chapters: Vec<String>,
    },
}

into_tool_contents!(GuideError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GuideSearchRequest {
    /// Words to find, ignoring case, such as `destructuring for loop` or `script window`; sections with more of
    /// the words come first.
    pub query: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GuideReadRequest {
    /// Chapter id or title, such as `functions` or `Syntax features`; without it, the chapters and their sections
    /// are listed.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub chapter: Option<String>,
    /// Section heading, such as `Destructuring`, or guide_search's `chapter > section`; without it, the entire
    /// chapter is returned.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub section: Option<String>,
}

impl GuideReadRequest {
    const PATH_SEPARATOR: &str = " > ";

    fn split_section_path(self) -> Self {
        let path = match (&self.chapter, &self.section) {
            (None, Some(path)) | (Some(path), None) => path.split_once(Self::PATH_SEPARATOR),
            _ => None,
        };

        match path {
            Some((chapter, section)) => Self {
                chapter: Some(chapter.trim().to_owned()),
                section: Some(section.trim().to_owned()),
            },
            None => self,
        }
    }
}

impl GuideSearchRequest {
    const RESULT_LIMIT: usize = 10;
    const SNIPPET_LIMIT: usize = 160;
}

struct SectionMatch<'a> {
    section: Section<'a>,
    word_count: usize,
    score: usize,
}

impl<'a> SectionMatch<'a> {
    const HEADING_WEIGHT: usize = 5;

    fn new(section: Section<'a>, words: &[String]) -> Option<Self> {
        let text = section.markdown.to_lowercase();
        let heading = section.heading.to_lowercase();
        let counts: Vec<usize> = words
            .iter()
            .map(|word| {
                let count = text.matches(word.as_str()).count();

                if count == 0 {
                    0
                } else {
                    count + Self::HEADING_WEIGHT * usize::from(heading.contains(word.as_str()))
                }
            })
            .collect();
        let word_count = counts.iter().filter(|count| **count > 0).count();

        (word_count > 0).then(|| Self {
            section,
            word_count,
            score: counts.iter().sum(),
        })
    }
}

#[tool_router(router = guide_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Searches the GreyScript scripting guide (the language, Greybel's syntax features, libraries, tools, program input and the game's mechanics) and returns matching sections to read with guide_read."
    )]
    async fn guide_search(&self, Parameters(params): Parameters<GuideSearchRequest>) -> String {
        let words: Vec<String> = params
            .query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let book = GuideBook::new();
        let mut matches: Vec<SectionMatch<'_>> = book
            .sections()
            .filter_map(|section| SectionMatch::new(section, &words))
            .collect();

        if matches.is_empty() {
            return "No guide section contains these words; try other words.".to_owned();
        }

        matches.sort_by_key(|entry| std::cmp::Reverse((entry.word_count, entry.score)));

        let mut text = String::new();

        if matches[0].word_count < words.len() {
            text.push_str("No section contains every word; these contain the most.\n");
        }

        for entry in matches.iter().take(GuideSearchRequest::RESULT_LIMIT) {
            let section = &entry.section;
            let snippet = section
                .markdown
                .lines()
                .map(str::trim)
                .find(|line| {
                    let line = line.to_lowercase();

                    !line.starts_with('#') && words.iter().any(|word| line.contains(word.as_str()))
                })
                .unwrap_or_default();
            let snippet: String = snippet
                .chars()
                .take(GuideSearchRequest::SNIPPET_LIMIT)
                .collect();

            let _ = writeln!(
                text,
                "{} > {}: {snippet}",
                section.chapter.id, section.heading
            );
        }

        if matches.len() > GuideSearchRequest::RESULT_LIMIT {
            let _ = writeln!(
                text,
                "... and {} more sections.",
                matches.len() - GuideSearchRequest::RESULT_LIMIT
            );
        }

        text
    }

    #[tool(
        description = "Reads the GreyScript scripting guide as Markdown: a chapter, one section of it, or, without a chapter, the list of chapters and their sections."
    )]
    async fn guide_read(
        &self,
        Parameters(params): Parameters<GuideReadRequest>,
    ) -> Result<String, GuideError> {
        let params = params.split_section_path();
        let book = GuideBook::new();

        if let (None, Some(heading)) = (&params.chapter, &params.section) {
            let sections: Vec<_> = book
                .sections()
                .filter(|section| section.heading.eq_ignore_ascii_case(heading))
                .collect();

            return match sections.as_slice() {
                [] => Err(GuideError::UnknownHeading(heading.clone())),
                [section] => Ok(section.markdown.to_owned()),
                sections => Err(GuideError::SectionChoice {
                    section: heading.clone(),
                    chapters: sections
                        .iter()
                        .map(|section| section.chapter.id.to_owned())
                        .collect(),
                }),
            };
        }

        let Some(name) = params.chapter else {
            let mut text = String::new();

            for chapter in book.chapters {
                let sections: Vec<&str> = chapter
                    .sections()
                    .iter()
                    .map(|section| section.heading)
                    .filter(|heading| *heading != chapter.id && *heading != chapter.title())
                    .collect();

                let _ = writeln!(
                    text,
                    "{} ({}): {}",
                    chapter.id,
                    chapter.title(),
                    sections.join(", ")
                );
            }

            return Ok(text);
        };
        let chapter = book
            .find_chapter(&name)
            .ok_or_else(|| GuideError::UnknownChapter(name.clone()))?;

        match params.section {
            None => Ok(chapter.markdown.to_owned()),
            Some(section) => chapter
                .sections()
                .into_iter()
                .find(|candidate| candidate.heading.eq_ignore_ascii_case(&section))
                .map(|section_match| section_match.markdown.to_owned())
                .ok_or(GuideError::UnknownSection {
                    chapter: chapter.id.to_owned(),
                    section,
                }),
        }
    }
}
