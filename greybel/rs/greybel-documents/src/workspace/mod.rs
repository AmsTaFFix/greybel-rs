mod check;
mod resolver;

use std::sync::Arc;

use check::Check;
use greybel_core::{Dialect, ParserOptions, SyntaxFeatures};
use greybel_library::Library;
pub use resolver::{DependencyResolver, Resolution};
use rustc_hash::FxHashMap;
use salsa::Setter;
use vscode_uri::Uri;

use crate::error::{DocumentError, Result};
use crate::graph::ModuleGraph;
use crate::options::DocumentOptions;
use crate::provider::{AsyncResourceProvider, ResourceProvider};
use crate::store::{Db, DocumentDatabase, Project, SourceFile, SourceFileTable};

pub struct Workspace<DB = DocumentDatabase> {
    db: DB,
    project: Project,
    projects: Vec<(DocumentOptions, Project)>,
    file_projects: FxHashMap<Uri, Project>,
    files: SourceFileTable,
}

impl Workspace {
    #[must_use]
    pub fn new(options: DocumentOptions) -> Self {
        Self::with_database(DocumentDatabase::default(), options)
    }
}

impl<DB: Db> Workspace<DB> {
    pub fn with_database(db: DB, options: DocumentOptions) -> Self {
        let project = Project::new(&db, options);

        Self {
            db,
            project,
            projects: Vec::new(),
            file_projects: FxHashMap::default(),
            files: SourceFileTable::default(),
        }
    }

    #[must_use]
    pub fn db(&self) -> &DB {
        &self.db
    }

    pub fn db_mut(&mut self) -> &mut DB {
        &mut self.db
    }

    #[must_use]
    pub fn project(&self) -> Project {
        self.project
    }

    #[must_use]
    pub fn options(&self) -> &DocumentOptions {
        self.project.options(&self.db)
    }

    pub fn set_options(&mut self, options: DocumentOptions) {
        if *self.options() != options {
            self.project.set_options(&mut self.db).to(options);

            let modules: Vec<Uri> = self
                .file_projects
                .keys()
                .filter(|uri| Library::is_module(uri))
                .cloned()
                .collect();

            for uri in modules {
                self.set_file_options(&uri, self.options().clone());
            }
        }
    }

    /// `greybel:` modules are Greybel source with every syntax feature, whatever the project allows its own files.
    fn create_library_options(options: DocumentOptions) -> DocumentOptions {
        DocumentOptions {
            parser: ParserOptions {
                dialect: Dialect::Greybel,
                strict_mode: false,
                syntax_features: SyntaxFeatures::ALL,
                ..options.parser
            },
            ..options
        }
    }

    pub fn set_file_options(&mut self, uri: &Uri, options: DocumentOptions) {
        let options = if Library::is_module(uri) {
            Self::create_library_options(options)
        } else {
            options
        };

        if let Some(file) = self.file(uri)
            && file.project(&self.db).options(&self.db) == &options
        {
            self.file_projects
                .insert(uri.clone(), *file.project(&self.db));

            return;
        }

        let project_match = self
            .projects
            .iter()
            .find(|(project_options, _)| project_options == &options)
            .map(|(_, project)| *project);
        let project = if options == *self.options() {
            self.project
        } else if let Some(project) = project_match {
            project
        } else {
            let project = Project::new(&self.db, options.clone());

            self.projects.push((options, project));

            project
        };

        self.file_projects.insert(uri.clone(), project);
        if let Some(file) = self.file(uri) {
            file.set_project(&mut self.db).to(project);
        }
    }

    pub fn clear_links(&mut self) {
        for file in self.files.iter() {
            file.set_links(&mut self.db).to(FxHashMap::default());
        }
    }

    #[must_use]
    pub fn file(&self, uri: &Uri) -> Option<SourceFile> {
        self.files.get(uri)
    }

    pub fn files(&self) -> impl Iterator<Item = SourceFile> + '_ {
        self.files.iter()
    }

    #[must_use]
    pub fn version(&self, uri: &Uri) -> Option<u32> {
        Some(self.file(uri)?.version(&self.db))
    }

    #[must_use]
    pub fn text(&self, uri: &Uri) -> Option<Arc<str>> {
        self.file(uri)?.text(&self.db).clone()
    }

    pub fn set_file(&mut self, uri: &Uri, text: impl Into<Arc<str>>) {
        self.store(uri, Some(text.into()));
    }

    pub fn remove_file(&mut self, uri: &Uri) -> bool {
        let exists = self.text(uri).is_some();

        self.store(uri, None);

        exists
    }

    #[must_use]
    pub fn dependents(&self, uri: &Uri) -> Vec<Uri> {
        let Some(file) = self.file(uri) else {
            return Vec::new();
        };
        let mut dependents: Vec<Uri> = self
            .files()
            .filter(|origin| {
                origin.text(&self.db).is_some()
                    && origin
                        .resolved_imports(&self.db)
                        .iter()
                        .any(|&(_, target)| target == file)
            })
            .map(|origin| origin.uri(&self.db).clone())
            .collect();

        dependents.sort();

        dependents
    }

    pub fn load(&mut self, entry: &Uri, provider: &impl ResourceProvider) -> Result<()> {
        DependencyResolver::new(entry.clone()).resolve(self, provider)
    }

    pub async fn load_async(
        &mut self,
        entry: &Uri,
        provider: &impl AsyncResourceProvider,
    ) -> Result<()> {
        DependencyResolver::new(entry.clone())
            .resolve_async(self, provider)
            .await
    }

    pub fn module_graph(&self, entry: &Uri) -> Result<ModuleGraph> {
        let Some(file) = self.file(entry) else {
            return Err(DocumentError::MissingTarget {
                target: entry.clone(),
            });
        };

        if let Some(error) = Check::new(&self.db).first_error(file) {
            return Err(error);
        }

        Ok(ModuleGraph::build(&self.db, file))
    }

    fn store(&mut self, uri: &Uri, text: Option<Arc<str>>) -> SourceFile {
        if Library::is_module(uri) && !self.file_projects.contains_key(uri) {
            self.set_file_options(uri, self.options().clone());
        }

        let project = self.file_projects.get(uri).copied().unwrap_or(self.project);

        self.files.store(&mut self.db, project, uri, text)
    }

    fn link(&mut self, origin: SourceFile, target: &str, file: SourceFile) {
        origin.link(&mut self.db, target, file);
    }
}
