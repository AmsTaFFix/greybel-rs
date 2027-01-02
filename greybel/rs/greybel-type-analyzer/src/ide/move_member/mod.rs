mod file_changes;
mod module_file;
mod moved_text;
mod refusal;

use std::collections::BTreeMap;

use file_changes::{FileChanges, InsertionPlace, LineRange, NewImport};
use greybel_core::{Ast, NodeId, NodeKind, Position, Range, Span};
use greybel_documents::{ImportKind, SourceFile, Uri};
use module_file::{Binding, ImportingFile, ModuleFile, contains, defined_names, is_variable};
use moved_text::{MovedText, MovedTextBuilder};
pub use refusal::MoveRefusal;
use rustc_hash::FxHashMap;

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::database::CommentSource;
use crate::ide::navigation::{ImportFlow, LinkScope, ReferenceSet};
use crate::ide::{Location, MemberLink, WorkspaceEdit};
use crate::member_access::MemberAccess;
use crate::model::{DocumentIndex, KeyRef, Site};

type Result<T> = std::result::Result<T, MoveRefusal>;

/// `Name.member = value` in the file of the module `Name`.
struct MovedMember<'w> {
    module: ModuleFile<'w>,
    name: &'w str,
    statement: NodeId,
    key: NodeId,
    lines: LineRange,
}

impl MovedMember<'_> {
    fn contains(&self, span: Span) -> bool {
        contains(self.lines.0, span)
    }
}

/// The analysis of a module alone.
#[derive(Clone, Copy)]
struct ModuleAnalysis<'w>(&'w Analysis);

impl<'w> ModuleAnalysis<'w> {
    const MODULE: DocumentIndex = 0;

    fn new(analyzer: Analyzer<'w>, module: &ModuleFile<'w>) -> Result<Self> {
        analyzer
            .file_analysis(module.source.file)
            .map(Self)
            .ok_or_else(|| {
                module
                    .source
                    .refusal(Span::empty(0), "the file can't be analyzed")
            })
    }

    /// The file with the declaration that the type name `name` means in the module.
    fn type_file(self, name: &str) -> Option<SourceFile> {
        let scope = self.0.model().type_scope();
        let declaration = scope.get(scope.find(Self::MODULE, name)?);

        self.0
            .documents()
            .get(declaration.document as usize)
            .copied()
    }

    fn visible_types(self) -> impl Iterator<Item = (&'w str, SourceFile)> {
        self.0
            .model()
            .type_scope()
            .visible_names(Self::MODULE)
            .filter_map(move |name| Some((name, self.type_file(name)?)))
    }

    fn types_declared_in(self, file: SourceFile) -> Vec<&'w str> {
        let document = self.0.document(file);

        self.0
            .model()
            .type_scope()
            .iter()
            .filter(|(_, declaration)| Some(declaration.document) == document)
            .map(|(_, declaration)| declaration.name.as_str())
            .collect()
    }
}

struct MemberMove<'w> {
    analyzer: Analyzer<'w>,
    member: MovedMember<'w>,
    target: ModuleFile<'w>,
    source_analysis: ModuleAnalysis<'w>,
    target_analysis: ModuleAnalysis<'w>,
}

/// The files that use the member, each with the places of `Name` in `Name.member`.
type Uses<'w> = BTreeMap<&'w Uri, (ImportingFile<'w>, Vec<Span>)>;

impl<'w> Analyzer<'w> {
    /// The edit that moves the member at `position` of a module to the module in the file `target`: its statement with
    /// the comment directly above, every use, and the `#import` lines that become necessary or useless.
    ///
    /// # Errors
    ///
    /// Refuses a move that the edit can't express or that would break the program.
    pub fn move_member(
        &self,
        uri: &Uri,
        position: Position,
        target: &Uri,
    ) -> Result<WorkspaceEdit> {
        MemberMove::new(*self, self.find_moved_member(uri, position)?, target)?.edit()
    }

    /// The refusals of `move_member` that the written code of the modules shows, if `position` is at the definition of
    /// the member: unlike the search for its uses, they need no analysis of the programs.
    ///
    /// # Errors
    ///
    /// Returns the refusal.
    pub fn check_member_move(&self, uri: &Uri, position: Position, target: &Uri) -> Result<()> {
        match self.member_defined_at(uri, position)? {
            Some(member) => MemberMove::new(*self, member, target)?.check_written_uses(),
            None => Ok(()),
        }
    }

    fn find_moved_member(self, uri: &Uri, position: Position) -> Result<MovedMember<'w>> {
        if let Some(member) = self.member_defined_at(uri, position)? {
            return Ok(member);
        }

        for location in self.definition(uri, position) {
            if let Some(member) = self.member_defined_at(&location.uri, location.range.start)? {
                return Ok(member);
            }
        }

        let place = Location {
            uri: uri.clone(),
            range: Range::new(position, position),
        };

        Err(MoveRefusal::at(
            place,
            "there is no member that a module defines with `Name.member = value`",
        ))
    }

    /// `None` if there is no name of a member in a statement `Name.member = value` of a module `Name`, as in a file that
    /// replaces the member of another one.
    fn member_defined_at(self, uri: &Uri, position: Position) -> Result<Option<MovedMember<'w>>> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Ok(None);
        };
        let definitions: Vec<(NodeId, NodeId, NodeId)> = ast
            .body()
            .iter()
            .filter_map(|&statement| {
                let NodeKind::Assignment(assignment) = ast.kind(statement) else {
                    return None;
                };
                let NodeKind::Member(member) = ast.kind(assignment.variable) else {
                    return None;
                };

                is_variable(ast, member.base).then_some((statement, member.base, member.identifier))
            })
            .collect();
        let member = definitions.iter().copied().find(|&(_, _, key)| {
            let span = ast.span(key);

            span.start <= offset && offset <= span.end
        });
        let Some((statement, base, key)) = member else {
            return Ok(None);
        };
        let is_import = ImportingFile::new(self, file).is_some_and(|file| {
            ast.name(base)
                .is_some_and(|name| file.binding_named(name).is_some())
        });

        if is_import {
            return Ok(None);
        }

        let module = ModuleFile::new(self, file)?;

        if ast.name(base) != Some(module.name) {
            return Ok(None);
        }

        let name = ast.text(key).unwrap_or_default();
        let again = definitions
            .iter()
            .filter(|&&(_, base, key)| {
                ast.name(base) == Some(module.name) && ast.text(key) == Some(name)
            })
            .nth(1);

        if let Some(&(_, _, again)) = again {
            return Err(module.source.refusal(
                ast.span(again),
                format!("`{name}` is defined a second time"),
            ));
        }

        let Some(lines) = LineRange::from_statement(ast, ast.span(statement)) else {
            return Err(module.source.refusal(
                ast.span(key),
                "other code stands in the lines of the member",
            ));
        };
        let blocks = &file.comments(self.workspace().db()).blocks;
        let declares_type = blocks.iter().any(|block| {
            block.spans.iter().any(|&span| contains(lines.0, span))
                && !(block.doc.types.is_empty() && block.doc.aliases.is_empty())
        });

        if declares_type {
            return Err(module
                .source
                .refusal(ast.span(key), "the comment of the member declares a type"));
        }

        Ok(Some(MovedMember {
            module,
            name,
            statement,
            key,
            lines,
        }))
    }

    /// The place of `module` in `module.key`, `module["key"]` or a call like `module.hasIndex("key")`.
    fn module_before_key(ast: &Ast, key: Range, module: &str) -> Option<Span> {
        ast.nodes().iter().find_map(|(id, _)| {
            let access = MemberAccess::from_node(ast, id)?;
            let base = ast.span(access.base);
            let key_span = MemberAccess::name_span(ast, access.key);
            let is_read = is_variable(ast, access.base)
                && ast.name(access.base) == Some(module)
                && base.end <= key_span.start
                && Self::range(ast, key_span) == key;

            is_read.then_some(base)
        })
    }

    /// Whether the project writes `./` before the path of a file in the same folder.
    fn has_dotted_imports(self) -> bool {
        let db = self.workspace().db();

        self.workspace()
            .files()
            .filter(|file| file.text(db).is_some())
            .any(|file| {
                file.imports(db)
                    .dependencies()
                    .any(|import| import.target.starts_with("./"))
            })
    }
}

impl<'w> MemberMove<'w> {
    fn new(analyzer: Analyzer<'w>, member: MovedMember<'w>, target: &Uri) -> Result<Self> {
        let Some(target_file) = analyzer.workspace().file(target) else {
            return Err(MoveRefusal::new(format!(
                "{} is no file of the workspace",
                target.label()
            )));
        };

        if target_file == member.module.source.file {
            return Err(MoveRefusal::new(format!(
                "`{}` already stands in {}",
                member.name,
                target.label()
            )));
        }

        let target = ModuleFile::new(analyzer, target_file)?;

        let source_analysis = ModuleAnalysis::new(analyzer, &member.module)?;
        let target_analysis = ModuleAnalysis::new(analyzer, &target)?;

        Ok(Self {
            analyzer,
            member,
            target,
            source_analysis,
            target_analysis,
        })
    }

    fn edit(&self) -> Result<WorkspaceEdit> {
        self.check_written_uses()?;

        let changes = self.change_files(self.find_uses()?)?;
        let has_dotted_imports = self.analyzer.has_dotted_imports();
        let mut edit = WorkspaceEdit::default();

        for change in changes {
            edit.changes.insert(
                change.file.uri.clone(),
                change.into_edits(has_dotted_imports),
            );
        }

        Ok(edit)
    }

    fn change_files(&self, mut files: Uses<'w>) -> Result<Vec<FileChanges<'w>>> {
        let (source, target) = (&self.member.module.source, &self.target.source);
        let own_uses = files
            .get(source.uri)
            .map_or(&[][..], |(_, spans)| spans.as_slice());
        let moved = MovedTextBuilder::new(self).build(own_uses)?;

        for file in [source, target] {
            files
                .entry(file.uri)
                .or_insert_with(|| (file.clone(), Vec::new()));
        }

        let mut changes = Vec::new();

        for (file, mut spans) in files.into_values() {
            if file.file == source.file {
                spans.retain(|&span| !self.member.contains(span));
            }

            changes.push(self.change_file(&file, &spans, &moved)?);
        }

        self.check_circles(&changes)?;

        Ok(changes)
    }

    /// Refuses a move for which `Name.member` in the files that know the module `Name` is reason enough.
    fn check_written_uses(&self) -> Result<()> {
        self.check_name_is_free()?;

        let module = &self.member.module;
        let mut uses = Uses::new();

        for file in self.importing_files(module) {
            let ast = file.ast;
            let mut spans = Vec::new();

            for (access, _) in module.accesses_in(&file) {
                match access.name_text(ast) {
                    Some(name) if name == self.member.name => spans.push(ast.span(access.base)),
                    None if !matches!(ast.kind(access.key), NodeKind::Literal(_)) => {
                        return Err(file.refusal(
                            ast.span(access.key),
                            format!("the computed key can be `{}`", self.member.name),
                        ));
                    }
                    _ => {}
                }
            }

            if !spans.is_empty() && !self.is_module_name_hidden(&file) {
                uses.insert(file.uri, (file, spans));
            }
        }

        self.change_files(uses).map(|_| ())
    }

    /// Whether the name of the old module can be a variable somewhere in `file`.
    fn is_module_name_hidden(&self, file: &ImportingFile<'w>) -> bool {
        let module = &self.member.module;
        let nodes = file
            .ast
            .nodes()
            .iter()
            .map(|(node, _)| node)
            .filter(|&node| {
                let is_declaration = file.file == module.source.file
                    && matches!(file.ast.kind(node), NodeKind::Assignment(assignment)
                        if assignment.variable == module.declaration);

                !is_declaration
            });

        defined_names(file.ast, nodes)
            .into_iter()
            .any(|(name, _)| Some(name) == module.name_in(file))
    }

    fn find_uses(&self) -> Result<Uses<'w>> {
        let source = &self.member.module.source;
        let key = Analyzer::range(source.ast, source.ast.span(self.member.key));
        let set =
            self.analyzer
                .reference_set(source.uri, key.start, ImportFlow::Value, LinkScope::Group);

        self.check_references(&set)?;

        let mut uses = Uses::new();

        for location in Analyzer::sort_locations(set.locations) {
            let file = self
                .analyzer
                .workspace()
                .file(&location.uri)
                .and_then(|file| ImportingFile::new(self.analyzer, file));
            let Some(file) = file else {
                continue;
            };
            let base = self
                .member
                .module
                .name_in(&file)
                .and_then(|name| Analyzer::module_before_key(file.ast, location.range, name));
            let Some(base) = base else {
                return Err(MoveRefusal::at(
                    location,
                    format!(
                        "`{}` isn't used here through the name of its module",
                        self.member.name
                    ),
                ));
            };
            let (_, spans) = uses.entry(file.uri).or_insert_with(|| (file, Vec::new()));

            spans.push(base);
        }

        Ok(uses)
    }

    /// The file of `module` and those that import it.
    fn importing_files(&self, module: &ModuleFile<'w>) -> Vec<ImportingFile<'w>> {
        let workspace = self.analyzer.workspace();

        self.analyzer
            .importers(ImportKind::runs_code)
            .remove(module.source.uri)
            .unwrap_or_default()
            .iter()
            .chain([module.source.uri])
            .filter_map(|uri| ImportingFile::new(self.analyzer, workspace.file(uri)?))
            .filter(|file| module.name_in(file).is_some())
            .collect()
    }

    fn check_references(&self, set: &ReferenceSet) -> Result<()> {
        if let Some(other) = set.group.first() {
            let (location, reason) = match &other.link {
                MemberLink::Use { text, location } => {
                    (location, format!("`{text}` can also be `{}`", other.name))
                }
                MemberLink::Override => (
                    &other.location,
                    format!("`{}` and the member override one another", other.name),
                ),
                MemberLink::TypeDeclaration { name } => (
                    &other.location,
                    format!("the type `{name}` declares the member"),
                ),
            };

            return Err(MoveRefusal::at(location.clone(), reason));
        }

        if let Some(builtin) = set.builtin_uses.first() {
            return Err(MoveRefusal::at(
                builtin.location.clone(),
                format!("`{}` can also be a built-in method", builtin.text),
            ));
        }

        let possible = Analyzer::sort_locations(
            set.possible_references
                .iter()
                .map(|(_, location)| location.clone())
                .collect(),
        );

        if let Some((first, others)) = possible.split_first() {
            let others = match others.len() {
                0 => String::new(),
                count => format!(", like {count} more"),
            };

            return Err(MoveRefusal::at(
                first.clone(),
                format!(
                    "this `{}` belongs to a value of unknown type{others}",
                    self.member.name
                ),
            ));
        }

        if let Some((_, location)) = set.passed_names.first() {
            return Err(MoveRefusal::at(
                location.clone(),
                "the called function uses this name as a key of the module",
            ));
        }

        match set.computed_keys.first() {
            Some(location) => Err(MoveRefusal::at(
                location.clone(),
                "the member is used through a computed key",
            )),
            None => Ok(()),
        }
    }

    fn check_name_is_free(&self) -> Result<()> {
        let (target, name) = (&self.target, self.member.name);
        let analysis = self.target_analysis.0;
        let (model, types) = (analysis.model(), analysis.types());
        let reason = format!("`{}` already has `{name}`", target.name);
        let declaration = Site {
            document: ModuleAnalysis::MODULE,
            node: target.declaration,
        };
        let taken = analysis
            .references()
            .slots(declaration)
            .iter()
            .flat_map(|&slot| types.object_maps(model.slot_type(slot)))
            .flat_map(|map| std::iter::once(map).chain(model.isa_chain(types, map)))
            .find_map(|map| model.map(map).own_entry(KeyRef::String(name)));

        if let Some(slot) = taken {
            let sites = analysis.references().definition_sites(slot).to_vec();
            let location = self.analyzer.locations(analysis, sites).into_iter().next();

            return Err(match location {
                Some(location) => MoveRefusal::at(location, reason),
                None => MoveRefusal::new(reason),
            });
        }

        let other_use = self.importing_files(target).into_iter().find_map(|file| {
            let (_, span) = target
                .accesses_in(&file)
                .into_iter()
                .find(|(access, _)| access.name_text(file.ast).as_deref() == Some(name))?;

            Some((file, span))
        });

        match other_use {
            Some((file, span)) => Err(file.refusal(span, reason)),
            None => Ok(()),
        }
    }

    /// Whether the move takes the last use of an import in `file`.
    fn is_obsolete(
        &self,
        binding: &Binding<'w>,
        file: &ImportingFile<'w>,
        spans: &[Span],
        moved: &MovedText<'w>,
    ) -> bool {
        let source = self.member.module.source.file;
        let target = self.target.source.file;
        let types = self.source_analysis.types_declared_in(binding.target);

        if file.file == source {
            let is_needed = binding.target == target && !spans.is_empty();

            return !is_needed
                && file.uses_binding(binding, &types, |span| self.member.contains(span))
                && !file.uses_binding(binding, &types, |span| !self.member.contains(span));
        }

        let is_needed =
            file.file == target && moved.modules.iter().any(|module| module.target == source);

        binding.target == source
            && !spans.is_empty()
            && !is_needed
            && !file.uses_binding(binding, &types, |span| !spans.contains(&span))
    }

    /// The changes in `file`, where `spans` are the places of the old module name outside the member itself.
    fn change_file(
        &self,
        file: &ImportingFile<'w>,
        spans: &[Span],
        moved: &MovedText<'w>,
    ) -> Result<FileChanges<'w>> {
        let source = self.member.module.source.file;
        let (is_source, is_target) = (file.file == source, file.file == self.target.source.file);

        if !spans.is_empty() {
            self.check_uses(file, spans)?;
        }

        let name = self.target.name_in(file).unwrap_or(self.target.name);
        let mut change = FileChanges::new(file.clone());

        change.names = spans.iter().map(|&span| (span, name)).collect();
        change.old_imports = file
            .bindings
            .iter()
            .filter(|binding| self.is_obsolete(binding, file, spans, moved))
            .copied()
            .collect();
        if is_source {
            change.removal = Some(self.member.lines);
        }

        if is_target {
            for &module in &moved.modules {
                if file.binding_of(module.target).is_none() {
                    change.add_import(module)?;
                }
            }

            // The module may use the member while it loads. That it does so at all means that it runs after the old
            // module, so the member needs nothing of its new one.
            let place = if !spans.is_empty() && self.target.runs_code() {
                InsertionPlace::After(self.target.declaration)
            } else {
                InsertionPlace::Before(self.target.exports)
            };

            change.insertion = Some((place, moved.text.clone()));
        } else if !spans.is_empty() && file.binding_of(self.target.source.file).is_none() {
            change.add_import(NewImport {
                name,
                target: self.target.source.file,
                uri: self.target.source.uri,
                path: None,
            })?;
        }

        Ok(change)
    }

    fn check_uses(&self, file: &ImportingFile<'w>, spans: &[Span]) -> Result<()> {
        let ast = file.ast;

        if file.file == self.member.module.source.file {
            let statement = ast.body().iter().find_map(|&statement| {
                let start = ast.span(statement).start;

                spans.iter().find(|span| span.start == start)
            });

            return match statement {
                Some(&span) => Err(file.refusal(
                    span,
                    format!("a statement of the module changes `{}`", self.member.name),
                )),
                None => self.check_module_name(file),
            };
        }

        if file.file == self.target.source.file {
            Ok(())
        } else {
            self.check_module_name(file)
        }
    }

    /// An import is hidden where a parameter or a variable has its name.
    fn check_module_name(&self, file: &ImportingFile<'w>) -> Result<()> {
        let name = self.target.name_in(file).unwrap_or(self.target.name);
        let nodes = file.ast.nodes().iter().map(|(node, _)| node);
        let variable = defined_names(file.ast, nodes)
            .into_iter()
            .find(|&(defined, _)| defined == name);

        match variable {
            Some((_, span)) => Err(file.refusal(
                span,
                format!("a variable has the name of the module `{name}`"),
            )),
            None => Ok(()),
        }
    }

    fn check_circles(&self, changes: &[FileChanges<'w>]) -> Result<()> {
        let db = self.analyzer.workspace().db();
        let mut importers: FxHashMap<Uri, Vec<Uri>> =
            self.analyzer.importers(ImportKind::runs_code);

        for change in changes {
            for binding in &change.old_imports {
                if let Some(origins) = importers.get_mut(binding.target.uri(db)) {
                    origins.retain(|origin| origin != change.file.uri);
                }
            }

            for import in &change.new_imports {
                importers
                    .entry(import.uri.clone())
                    .or_default()
                    .push(change.file.uri.clone());
            }
        }

        for change in changes {
            for import in &change.new_imports {
                if let Some(chain) = find_import_chain(&importers, import.uri, change.file.uri) {
                    let chain: Vec<String> = std::iter::once(change.file.uri)
                        .chain(chain)
                        .map(Uri::label)
                        .collect();

                    return Err(MoveRefusal::new(format!(
                        "the modules would import each other in a circle: {}",
                        chain.join(" -> ")
                    )));
                }
            }
        }

        Ok(())
    }
}

/// The files from `start` to `end` with each importing the next one.
fn find_import_chain<'a>(
    importers: &'a FxHashMap<Uri, Vec<Uri>>,
    start: &'a Uri,
    end: &'a Uri,
) -> Option<Vec<&'a Uri>> {
    let mut next_files: FxHashMap<&Uri, Option<&Uri>> = FxHashMap::from_iter([(end, None)]);
    let mut queue = vec![end];
    let mut index = 0;

    while let Some(&file) = queue.get(index) {
        index += 1;

        if file == start {
            return Some(
                std::iter::successors(Some(file), |file| next_files.get(file).copied().flatten())
                    .collect(),
            );
        }

        for importer in importers.get(file).into_iter().flatten() {
            next_files.entry(importer).or_insert_with(|| {
                queue.push(importer);

                Some(file)
            });
        }
    }

    None
}
