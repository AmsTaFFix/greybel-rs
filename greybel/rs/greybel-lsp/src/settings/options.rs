use greybel_core::Dialect;
use greybel_documents::{DocumentOptions, PathResolution, Uri};
use greybel_project::Indentation;
use greybel_transpiler::{BeautifyOptions, Indentation as BeautifyIndentation};
use greybel_type_analyzer::{Analyzer, DiagnosticOptions, InlayHintOptions};

use super::LanguageServerSettings;

impl LanguageServerSettings {
    #[must_use]
    pub fn file_pattern(&self) -> String {
        Self::file_pattern_for(&self.source.extensions)
    }

    #[must_use]
    pub fn file_pattern_for(extensions: &[String]) -> String {
        match extensions {
            [extension] => format!("**/*.{extension}"),
            extensions => format!("**/*.{{{}}}", extensions.join(",")),
        }
    }

    #[must_use]
    pub fn create_resolution(&self, folders: &[Uri]) -> PathResolution {
        PathResolution::new(self.source.extensions.iter().cloned())
            .with_folders(folders.iter().cloned())
    }

    #[must_use]
    pub fn create_document_options(&self, dialect: Dialect) -> DocumentOptions {
        let mut options = Analyzer::document_options(dialect);

        options.parser.strict_mode = self.source.strict_mode;
        options.parser.syntax_features = self.source.syntax_settings().features();

        options
    }

    #[must_use]
    pub fn diagnostic_options(&self) -> DiagnosticOptions {
        self.source.diagnostic_options()
    }

    #[must_use]
    pub fn inlay_hint_options(&self) -> InlayHintOptions {
        let hints = &self.inlay_hints;

        InlayHintOptions {
            variable_types: hints.variable_types,
            parameter_names: hints.parameter_names,
            parameter_types: hints.parameter_types,
            return_types: hints.return_types,
        }
    }

    #[must_use]
    pub fn beautify_options(&self) -> BeautifyOptions {
        let format = &self.source.format;

        BeautifyOptions {
            retain_parentheses: format.retain_parentheses,
            indentation: match format.indentation {
                Indentation::Tab => BeautifyIndentation::Tab,
                Indentation::Whitespace => BeautifyIndentation::Spaces(
                    usize::try_from(format.indentation_spaces).unwrap_or(usize::MAX),
                ),
            },
        }
    }
}
