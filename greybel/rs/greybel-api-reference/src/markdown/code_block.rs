use pulldown_cmark::CodeBlockKind;

use crate::code_highlighter::CodeHighlighter;
use crate::protocol::{Block, Highlight, Token};

pub(super) struct CodeBlock {
    language: Option<String>,
    pub(super) text: String,
}

impl CodeBlock {
    pub(super) const SCRIPT_LANGUAGES: [&str; 2] = ["greyscript", "greybel"];

    pub(super) fn new(kind: &CodeBlockKind<'_>) -> Self {
        let language = match kind {
            CodeBlockKind::Fenced(info) => info.split_whitespace().next(),
            CodeBlockKind::Indented => None,
        };

        Self {
            language: language
                .filter(|language| !Self::SCRIPT_LANGUAGES.contains(language))
                .map(str::to_owned),
            text: String::new(),
        }
    }

    pub(super) fn into_block(self, highlighter: &CodeHighlighter) -> Block {
        let text = self.text.trim_end_matches('\n');
        let tokens = match &self.language {
            None => highlighter.highlight_code(text),
            Some(_) => vec![Token {
                text: text.to_owned(),
                highlight: Highlight::Plain,
                link: None,
            }],
        };

        Block::Code {
            tokens,
            language: self.language,
        }
    }
}
