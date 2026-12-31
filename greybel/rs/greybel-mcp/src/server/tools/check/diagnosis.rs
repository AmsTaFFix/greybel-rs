use std::sync::Arc;

use greybel_documents::{PathResolution, Uri, Workspace};
use greybel_documents_fs_provider::FsProvider;
use greybel_library::Library;
use greybel_type_analyzer::{Analyzer, Database, Diagnostic, DiagnosticOptions, Dialect, Severity};

use crate::server::request::{Location, RequestError, RequestProject, SourceDocument};
use crate::server::tools::code::CodeProject;

/// `greybel:` module problems are Greybel's, not the user's.
pub struct Diagnosis {
    workspace: Workspace<Database>,
    files: Vec<Uri>,
    programs: Vec<Uri>,
    modules: Vec<Uri>,
    options: DiagnosticOptions,
    environment: Option<String>,
}

pub struct Problem {
    uri: Uri,
    diagnostic: Diagnostic,
}

impl Diagnosis {
    pub fn new(source: SourceDocument) -> Result<Self, RequestError> {
        let is_code = matches!(source, SourceDocument::Code(_));
        let (entry, memory) = source.into_documents();
        let project = RequestProject::open(&entry, None)?;
        let provider = FsProvider::new(
            PathResolution::new(project.manifest.source.extensions.clone())
                .with_base_folder(project.root.clone(), &entry),
        )
        .with_memory(Arc::new(memory));
        let mut options = Analyzer::document_options(Dialect::GreyScript);

        options.parser.strict_mode = project.manifest.source.strict_mode;
        options.parser.syntax_features = project.manifest.source.syntax_settings().features();
        options.parser.environment = project.build_variables.clone().into_iter().collect();

        let mut workspace = Workspace::with_database(Database::default(), options);

        workspace.load(&entry, &provider)?;

        let mut files: Vec<Uri> = workspace
            .files()
            .map(|file| file.uri(workspace.db()).clone())
            .filter(|uri| *uri != entry && !Library::is_module(uri))
            .collect();

        if let Some(root) = project.root.as_ref().filter(|_| !is_code) {
            for file in CodeProject::find_source_files(&provider, root, &project.manifest) {
                if workspace.file(&file).is_none() {
                    workspace.load(&file, &provider)?;
                }
            }
        }

        files.sort();

        let mut programs = Analyzer::new(&workspace).entry_uris(&entry);
        let entries = project.entries();

        for program in &entries {
            if workspace.file(program).is_some() && !programs.contains(program) {
                programs.push(program.clone());
            }
        }

        let (programs, modules) = if is_code {
            (programs, Vec::new())
        } else {
            Analyzer::split_module_roots(programs, &entries)
        };

        files.insert(0, entry);

        Ok(Self {
            workspace,
            files,
            programs,
            modules,
            options: project.manifest.source.diagnostic_options(),
            environment: RequestProject::describe_variables(&project.build_variables, "build"),
        })
    }

    pub fn environment(&self) -> Option<&str> {
        self.environment.as_deref()
    }

    pub fn problems(&self) -> Vec<Problem> {
        let analyzer = Analyzer::new(&self.workspace);

        self.files
            .iter()
            .flat_map(|uri| {
                let mut diagnostics = self.options.apply(analyzer.all_root_diagnostics(
                    uri,
                    &self.programs,
                    &self.modules,
                ));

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
    pub fn is_hint(&self) -> bool {
        self.diagnostic.severity == Severity::Hint
    }

    pub fn text(&self) -> String {
        let start = self.diagnostic.range.start;
        let severity = match self.diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Information => "information",
            Severity::Hint => "hint",
        };

        format!(
            "{}: {severity}: {}",
            Location {
                uri: &self.uri.to_string(),
                line: start.line,
                character: start.character,
            },
            self.diagnostic.message
        )
    }
}
