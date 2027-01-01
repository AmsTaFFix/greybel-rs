use std::hash::{Hash, Hasher};
use std::sync::Arc;

use greybel_core::{IdentifierKind, NodeKind};
use greybel_documents::{ImportKind, SourceFile, Workspace};
use greybel_symbols::names::GLOBALS;
use rustc_hash::{FxHashMap, FxHashSet, FxHasher};
use salsa::Setter;

use crate::analysis::Analysis;
use crate::database::{CommentSource, Database, Db};
use crate::infer::{Inference, SharedInference};
use crate::program::Program;

/// The modules that are analyzed once for all programs that import them.
#[salsa::input(singleton)]
pub struct SharedModules {
    #[returns(ref)]
    program: Option<Arc<SharedProgram>>,
}

impl SharedModules {
    /// The list stays while it lacks less than one file in this many.
    const MAX_MISSING_PART: usize = 8;
    /// Fewer programs are analyzed one by one.
    const MIN_PROGRAMS: usize = 3;

    /// Finds the shared modules among the files with text and analyzes them, unless the last analysis holds. Until the
    /// next call after a change of one, each program is analyzed alone. Returns whether `is_interrupted` let it finish.
    pub fn update(workspace: &mut Workspace<Database>, is_interrupted: impl Fn() -> bool) -> bool {
        let current = Self::files(workspace.db());
        let files = Self::find(workspace, current);

        if files == current && (files.is_empty() || SharedProgram::get(workspace.db()).is_some()) {
            return true;
        }

        let program = SharedProgram::new(workspace.db(), &files, &is_interrupted);

        if program.is_none() && is_interrupted() {
            return false;
        }

        Self::set(workspace, program);

        true
    }

    /// Frees what `update` keeps.
    pub fn clear(workspace: &mut Workspace<Database>) {
        if !Self::files(workspace.db()).is_empty() {
            Self::set(workspace, None);
        }
    }

    /// Without the text of one of these, the analysis doesn't hold.
    #[must_use]
    pub fn files(db: &Database) -> &[SourceFile] {
        Self::try_get(db)
            .and_then(|shared| shared.program(db).as_ref())
            .map_or(&[], |program| program.program.files())
    }

    /// Whether `file` by itself could be one of `files`.
    #[must_use]
    pub fn can_hold(db: &Database, file: SourceFile) -> bool {
        is_plain_module(db, file)
    }

    fn set(workspace: &mut Workspace<Database>, program: Option<SharedProgram>) {
        let program = program.map(Arc::new);

        match Self::try_get(workspace.db()) {
            Some(shared) => {
                shared.set_program(workspace.db_mut()).to(program);
            }
            None => {
                Self::new(workspace.db_mut(), program);
            }
        }
    }

    /// Modules that only depend on other shared modules and can't change the globals of a program. Returns `current`
    /// while it lacks few of them, as a program analyzes these faster than a new list takes.
    fn find(workspace: &Workspace<Database>, current: &[SourceFile]) -> Vec<SourceFile> {
        let db = workspace.db();
        let mut imports: FxHashMap<SourceFile, Vec<SourceFile>> = FxHashMap::default();
        let mut imported_files: FxHashSet<SourceFile> = FxHashSet::default();
        let mut excluded_files: FxHashSet<SourceFile> = FxHashSet::default();

        for file in workspace.files().filter(|file| file.text(db).is_some()) {
            let mut targets = Vec::new();

            for &(kind, target) in file.resolved_imports(db) {
                if kind == ImportKind::Import {
                    targets.push(target);
                } else if kind.is_dependency() {
                    excluded_files.insert(target);
                }
            }

            imported_files.extend(&targets);
            imports.insert(file, targets);
        }

        let known_files: FxHashSet<SourceFile> = current.iter().copied().collect();
        let mut files: FxHashSet<SourceFile> = imported_files
            .iter()
            .chain(current)
            .copied()
            .filter(|file| {
                imports.contains_key(file)
                    && !excluded_files.contains(file)
                    && is_plain_module(db, *file)
            })
            .collect();

        Self::remove_open_files(&mut files, &imports);

        let program_count = imports
            .iter()
            .filter(|(file, targets)| {
                !imported_files.contains(file)
                    && !known_files.contains(file)
                    && targets.iter().any(|target| files.contains(target))
            })
            .count();

        if program_count < Self::MIN_PROGRAMS {
            return Vec::new();
        }

        let mut kept_files: FxHashSet<SourceFile> = known_files.clone();

        kept_files.retain(|file| files.contains(file));
        Self::remove_open_files(&mut kept_files, &imports);

        if kept_files.len() == current.len()
            && files.len() - current.len() <= current.len() / Self::MAX_MISSING_PART
        {
            return current.to_vec();
        }

        let mut files: Vec<SourceFile> = files.into_iter().collect();

        files.sort_by_key(|file| file.uri(db));

        files
    }

    /// Leaves the files that only import one another.
    fn remove_open_files(
        files: &mut FxHashSet<SourceFile>,
        imports: &FxHashMap<SourceFile, Vec<SourceFile>>,
    ) {
        loop {
            let others = files.clone();

            files.retain(|file| imports[file].iter().all(|target| others.contains(target)));

            if files.len() == others.len() {
                return;
            }
        }
    }
}

#[salsa::tracked(returns(copy))]
fn is_plain_module(db: &dyn Db, file: SourceFile) -> bool {
    let links = file.links(db);
    let has_only_imports = file.imports(db).dependencies().all(|import| {
        import.kind == ImportKind::Import
            && links
                .get(&import.target)
                .is_some_and(|target| target.text(db).is_some())
    });

    has_only_imports
        && file.parse(db).ast().is_some_and(|ast| {
            ast.nodes().iter().all(|(_, node)| match &node.kind {
                NodeKind::Identifier(identifier) => {
                    identifier.kind == IdentifierKind::Property
                        || ast.resolve(identifier.name) != GLOBALS
                }
                NodeKind::Class(_)
                | NodeKind::Enum(_)
                | NodeKind::TypeStatement(_)
                | NodeKind::ImportCode(_)
                | NodeKind::Include(_) => false,
                _ => true,
            })
        })
}

/// What the diagnostics of a program that continued from the shared modules depend on. Those outside the program count
/// too: a call or an assignment there can change a type of a module that it runs.
#[derive(Debug)]
pub(crate) struct SharedState {
    program_hash: u64,
    /// A hash of what is reported on each module.
    diagnostics: FxHashMap<SourceFile, u64>,
}

impl SharedState {
    fn new(program_hash: u64, analysis: &Analysis) -> Self {
        let diagnostics = analysis
            .documents()
            .iter()
            .zip(0..)
            .map(|(&file, document)| {
                let mut hasher = FxHasher::default();

                analysis.diagnostics(document).hash(&mut hasher);
                analysis.diagnostic_omissions(document).hash(&mut hasher);

                (file, hasher.finish())
            })
            .collect();

        Self {
            program_hash,
            diagnostics,
        }
    }

    /// The state that `analysis`, of the program of `file`, continued from.
    pub(crate) fn of(db: &dyn Db, file: SourceFile, analysis: &Analysis) -> Option<Arc<Self>> {
        let shared = SharedProgram::get(db)?;

        (shared.contains(file) || analysis.document(file) != Some(0)).then(|| shared.state.clone())
    }

    /// Whether the diagnostics on `file` still hold. Most changes of a module leave those on the others as they are,
    /// so a shared module only asks for a new analysis if the report on it changed.
    pub(crate) fn holds(&self, db: &dyn Db, file: SourceFile) -> bool {
        SharedProgram::get(db).is_some_and(|shared| {
            let hash = shared.state.diagnostics.get(&file);

            shared.state.program_hash == self.program_hash
                || (hash.is_some() && hash == self.diagnostics.get(&file))
        })
    }
}

/// The analysis of the shared modules without a program around them.
pub struct SharedProgram {
    program: Program,
    state: Arc<SharedState>,
    inference: SharedInference,
}

impl SharedProgram {
    /// `None` once one of its files changed.
    pub(crate) fn get(db: &dyn Db) -> Option<&Self> {
        let shared = SharedModules::try_get(db)?;

        is_current(db, shared)
            .then(|| shared.program(db).as_deref())
            .flatten()
    }

    /// `None` also once `is_interrupted`.
    fn new(db: &dyn Db, files: &[SourceFile], is_interrupted: &dyn Fn() -> bool) -> Option<Self> {
        if files.is_empty() {
            return None;
        }

        let program = Program::from_files(files.to_vec());
        let mut inference =
            Inference::run_shared(program.inputs(db)?, program.api(db), is_interrupted)?;
        let analysis = inference.analysis_mut();

        program.add_file_diagnostics(db, analysis, 0..files.len());
        analysis.set_documents(files.to_vec());
        analysis.share();

        Some(Self {
            state: Arc::new(SharedState::new(
                program.program_hash(db),
                inference.analysis(),
            )),
            program,
            inference,
        })
    }

    pub(crate) fn contains(&self, file: SourceFile) -> bool {
        self.program.contains(file)
    }

    /// The analysis of each shared module.
    pub(crate) fn analysis(&self) -> &Analysis {
        self.inference.analysis()
    }

    /// The analysis of `file` with every shared module. `None` for a file of another project, whose options differ.
    pub(crate) fn module_analysis(db: &dyn Db, file: SourceFile) -> Option<&Analysis> {
        let shared = Self::get(db)?;

        (shared.contains(file) && file.project(db) == shared.program.files()[0].project(db))
            .then(|| shared.analysis())
    }

    /// Analyzes the program of `file`, if it has shared modules. Its documents begin with all shared modules, also
    /// those that it doesn't run; `Analysis::document` skips these. `None` also once `is_interrupted`.
    pub(crate) fn analyze(
        &self,
        db: &dyn Db,
        file: SourceFile,
        is_interrupted: &dyn Fn() -> bool,
    ) -> Option<Analysis> {
        if self.program.contains(file) {
            return None;
        }

        let files = Program::new(db, file);
        let own_files: Vec<SourceFile> = files
            .files()
            .iter()
            .copied()
            .filter(|&file| !self.program.contains(file))
            .collect();

        if own_files.len() == files.files().len()
            || own_files.iter().any(|file| !self.can_extend(db, *file))
        {
            return None;
        }

        let own_count = own_files.len();
        let program = Program::from_files([self.program.files(), &own_files].concat());
        let count = program.files().len();
        let inputs = program.inputs(db)?;
        let (mut analysis, checked_documents) =
            Inference::run_layer(inputs, program.api(db), &self.inference, is_interrupted)?;
        let documents = checked_documents
            .into_iter()
            .map(|document| document as usize)
            .chain(count - own_count..count);

        program.add_file_diagnostics(db, &mut analysis, documents);
        analysis.set_documents(program.into_files());
        analysis.set_other_documents(
            self.program
                .files()
                .iter()
                .copied()
                .filter(|&file| !files.contains(file))
                .collect(),
        );

        Some(analysis)
    }

    /// Classes are found by name in the whole program, and the first custom type of a program turns checks on.
    fn can_extend(&self, db: &dyn Db, file: SourceFile) -> bool {
        let has_types = self
            .inference
            .analysis()
            .model()
            .custom_types()
            .next()
            .is_some();

        file.project(db) == self.program.files()[0].project(db)
            && (has_types
                || file
                    .comments(db)
                    .blocks
                    .iter()
                    .all(|block| block.doc.types.is_empty()))
            && file.parse(db).ast().is_some_and(|ast| {
                ast.nodes().iter().all(|(_, node)| match &node.kind {
                    NodeKind::Class(_) => false,
                    NodeKind::TypeStatement(_) => has_types,
                    _ => true,
                })
            })
    }
}

#[salsa::tracked(returns(copy))]
fn is_current(db: &dyn Db, shared: SharedModules) -> bool {
    shared
        .program(db)
        .as_ref()
        .is_some_and(|shared| shared.program.program_hash(db) == shared.state.program_hash)
}
