//! Implements `check` using the language server's syntax and type-analysis diagnostics.

use std::sync::Arc;

use greybel_core::{ColumnSettings, LineIndex};
use greybel_documents::{DocumentError, PathResolution, Uri, Workspace};
use greybel_documents_fs_provider::FsProvider;
use greybel_project::ProjectError;
use greybel_type_analyzer::{
    Analyzer, Database, Diagnostic, DiagnosticKind, DiagnosticOptions, Dialect, Severity,
};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Server;
use super::source::{Source, SourceError, display_path, into_tool_contents, place, project_of};

#[derive(Debug, thiserror::Error)]
enum DiagnosticError {
    #[error("{0}")]
    Source(#[from] SourceError),
    #[error("{0}")]
    Project(#[from] ProjectError),
    #[error("{0}")]
    Document(#[from] DocumentError),
}

into_tool_contents!(DiagnosticError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CheckRequest {
    /// GreyScript source with imports resolved from the current folder.
    pub code: Option<String>,
    /// GreyScript file path; imported files are checked too.
    pub path: Option<String>,
}

/// Problems of the checked files, in the order of the text output.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckReport {
    pub problems: Vec<CheckProblem>,
}

/// One diagnostic.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckProblem {
    /// File path as the text output shows it.
    pub path: String,
    /// The file's URI.
    pub uri: String,
    /// 1-based lines and 1-based UTF-16 columns; `end` is exclusive.
    pub range: CheckRange,
    pub severity: CheckSeverity,
    /// The diagnostic's code, as used in `greybel.json` `diagnostics` and ignore comments.
    pub code: String,
    pub message: String,
    /// For `unresolved-reference`: the identifier the diagnostic is about, read from the source at `range`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckRange {
    pub start: CheckPosition,
    pub end: CheckPosition,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckPosition {
    pub line: u32,
    pub character: u32,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CheckSeverity {
    Error,
    Warning,
    Information,
    Hint,
}

impl From<Severity> for CheckSeverity {
    fn from(severity: Severity) -> Self {
        match severity {
            Severity::Error => Self::Error,
            Severity::Warning => Self::Warning,
            Severity::Information => Self::Information,
            Severity::Hint => Self::Hint,
        }
    }
}

/// Source workspace and checked files: entry first, followed by imports sorted by URI.
struct Check {
    workspace: Workspace<Database>,
    files: Vec<Uri>,
    options: DiagnosticOptions,
}

/// Diagnostic with its containing document.
struct Problem {
    uri: Uri,
    diagnostic: Diagnostic,
}

#[tool_router(router = check_router, vis = "pub(super)")]
impl Server {
    #[tool(
        description = "Checks GreyScript code or a file and its imports for syntax errors and type-analyzer diagnostics, as in the language server.",
        output_schema = rmcp::handler::server::tool::schema_for_output::<CheckReport>()
    )]
    async fn check(
        &self,
        Parameters(params): Parameters<CheckRequest>,
    ) -> Result<CallToolResult, DiagnosticError> {
        let check = Check::new(Source::of(params.code, params.path)?)?;
        let problems = check.problems();
        let text = if problems.is_empty() {
            "No problems found.".to_owned()
        } else {
            problems
                .iter()
                .map(Problem::text)
                .collect::<Vec<_>>()
                .join("\n")
        };
        let report = CheckReport {
            problems: problems
                .iter()
                .map(|problem| problem.report(&check.workspace))
                .collect(),
        };
        let mut result = CallToolResult::success(vec![ContentBlock::text(text)]);

        result.structured_content =
            Some(serde_json::to_value(report).expect("the report serializes"));

        Ok(result)
    }
}

impl Check {
    /// Loads `source` and all imported files.
    fn new(source: Source) -> Result<Self, DiagnosticError> {
        let (entry, memory) = source.documents();
        let project = project_of(&entry, None)?;
        let provider = FsProvider::new(PathResolution::new(project.manifest.extensions.clone()))
            .with_memory(Arc::new(memory));
        let mut options = Analyzer::document_options(Dialect::GreyScript);

        options.parser.strict_mode = project.manifest.strict_mode;
        options.parser.syntax_features = project.manifest.syntax.features();

        let mut workspace = Workspace::with_database(Database::default(), options);

        workspace.load(&entry, &provider)?;

        let mut files: Vec<Uri> = workspace
            .files()
            .map(|file| file.uri(workspace.db()).clone())
            .filter(|uri| *uri != entry)
            .collect();

        files.sort();
        files.insert(0, entry);

        Ok(Self {
            workspace,
            files,
            options: project.manifest.diagnostic_options(),
        })
    }

    /// Per-file diagnostics in file order, sorted by source position.
    fn problems(&self) -> Vec<Problem> {
        let analyzer = Analyzer::new(&self.workspace);

        self.files
            .iter()
            .flat_map(|uri| {
                let mut diagnostics = self.options.apply(analyzer.all_diagnostics(uri));

                diagnostics.sort_by_key(|diagnostic| {
                    (
                        diagnostic.range.start.line,
                        diagnostic.range.start.character,
                    )
                });

                diagnostics.into_iter().map(|diagnostic| Problem {
                    uri: uri.clone(),
                    diagnostic,
                })
            })
            .collect()
    }
}

impl Problem {
    /// Formats a diagnostic as `file:line:character: severity: message`.
    fn text(&self) -> String {
        let start = self.diagnostic.range.start;

        format!(
            "{}: {}: {}",
            place(&self.uri.to_string(), start.line, start.character),
            severity_label(self.diagnostic.severity),
            self.diagnostic.message
        )
    }

    /// Structured form of the diagnostic, for `CheckReport`.
    fn report(&self, workspace: &Workspace<Database>) -> CheckProblem {
        let range = self.diagnostic.range;

        CheckProblem {
            path: display_path(&self.uri.to_string()),
            uri: self.uri.to_string(),
            range: CheckRange {
                start: CheckPosition {
                    line: range.start.line,
                    character: range.start.character,
                },
                end: CheckPosition {
                    line: range.end.line,
                    character: range.end.character,
                },
            },
            severity: self.diagnostic.severity.into(),
            code: self.diagnostic.kind.code().to_owned(),
            message: self.diagnostic.message.clone(),
            name: self.name(workspace),
        }
    }

    /// The identifier an `unresolved-reference` diagnostic is about, read from the source at its range.
    fn name(&self, workspace: &Workspace<Database>) -> Option<String> {
        if self.diagnostic.kind != DiagnosticKind::UnresolvedReference {
            return None;
        }

        let text = workspace.text(&self.uri)?;
        let lines = LineIndex::new(&text);
        let range = self.diagnostic.range;
        let start = lines.offset(range.start, ColumnSettings::default())?;
        let end = lines.offset(range.end, ColumnSettings::default())?;

        text.get(start as usize..end as usize).map(str::to_owned)
    }
}

/// Diagnostic severity label, as used in the text output.
fn severity_label(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Information => "information",
        Severity::Hint => "hint",
    }
}
