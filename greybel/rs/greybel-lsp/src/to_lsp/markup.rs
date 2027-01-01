use gen_lsp_types as lsp;
use greybel_type_analyzer::{Documentation, Hover, HoverKind, SignatureHelp};

use super::ToLsp;

pub struct Markup {
    pub markdown: bool,
    pub language: &'static str,
}

impl Markup {
    pub const SIGNATURE_LANGUAGE: &'static str = "greyscript-signature";

    #[must_use]
    pub fn format_hover(&self, hover: &Hover) -> lsp::Hover {
        let heading = match hover.kind {
            HoverKind::Signature => self.format_code(Self::SIGNATURE_LANGUAGE, &hover.text),
            HoverKind::Sentence => hover.text.clone(),
        };
        let mut sections = vec![heading];

        if let Some(documentation) = &hover.documentation {
            sections.extend(self.create_documentation_sections(documentation));
        }

        lsp::Hover {
            contents: lsp::Contents::MarkupContent(self.create_content(self.join(&sections))),
            range: Some(hover.range.to_lsp()),
        }
    }

    #[must_use]
    pub fn format_signature_help(
        &self,
        signatures: &[SignatureHelp],
    ) -> Option<lsp::SignatureHelp> {
        let first = signatures.first()?;

        Some(lsp::SignatureHelp {
            signatures: signatures
                .iter()
                .map(|signature| self.format_signature(signature))
                .collect(),
            active_signature: Some(0),
            active_parameter: Some(lsp::ActiveParameter::Int(Self::to_active_parameter(first))),
        })
    }

    fn format_signature(&self, help: &SignatureHelp) -> lsp::SignatureInformation {
        let parameters = help
            .parameters
            .iter()
            .map(|parameter| lsp::ParameterInformation {
                label: lsp::ParameterInformationLabel::String(parameter.label.clone()),
                documentation: parameter.documentation.as_ref().map(|text| {
                    lsp::Documentation::MarkupContent(self.create_content(text.clone()))
                }),
            })
            .collect();

        lsp::SignatureInformation {
            label: help.label.clone(),
            documentation: help.documentation.as_ref().map(|documentation| {
                // Each parameter shows its own text.
                self.format_documentation(&Documentation {
                    parameters: Vec::new(),
                    ..documentation.clone()
                })
            }),
            parameters: Some(parameters),
            active_parameter: Some(lsp::ActiveParameter::Int(Self::to_active_parameter(help))),
        }
    }

    fn to_active_parameter(help: &SignatureHelp) -> u32 {
        u32::try_from(help.active_parameter).unwrap_or(u32::MAX)
    }

    #[must_use]
    pub fn format_documentation(&self, documentation: &Documentation) -> lsp::Documentation {
        let text = self.join(&self.create_documentation_sections(documentation));

        lsp::Documentation::MarkupContent(self.create_content(text))
    }

    fn create_content(&self, value: String) -> lsp::MarkupContent {
        lsp::MarkupContent {
            kind: if self.markdown {
                lsp::MarkupKind::Markdown
            } else {
                lsp::MarkupKind::PlainText
            },
            value,
        }
    }

    fn format_code(&self, language: &str, code: &str) -> String {
        if self.markdown {
            format!("```{language}\n{code}\n```")
        } else {
            code.to_owned()
        }
    }

    fn create_documentation_sections(&self, documentation: &Documentation) -> Vec<String> {
        let mut sections = Vec::new();

        if let Some(description) = &documentation.description {
            sections.push(description.clone());
        }

        let lines = documentation.signature_lines(self.markdown);

        if !lines.is_empty() {
            sections.push(lines.join("\n"));
        }

        if !documentation.examples.is_empty() {
            let heading = if self.markdown {
                "#### Examples"
            } else {
                "Examples:"
            };

            sections.push(format!(
                "{heading}\n{}",
                self.format_code(self.language, &documentation.examples.join("\n"))
            ));
        }

        sections
    }

    fn join(&self, sections: &[String]) -> String {
        sections.join(if self.markdown { "\n\n---\n\n" } else { "\n\n" })
    }
}
