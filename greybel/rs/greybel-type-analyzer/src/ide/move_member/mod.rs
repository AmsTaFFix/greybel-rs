mod moved_text;

use greybel_core::{Position, Span};
use greybel_documents::{SourceFile, Uri};
use moved_text::{MovedText, MovedTextBuilder};

use super::module_edit::{
    Binding, EditRefusal, FileChanges, ImportingFile, InsertionPlace, ModuleFile, ModuleMember,
    NewImport, Result, Uses, defined_names,
};
use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::ide::WorkspaceEdit;
use crate::model::{DocumentIndex, KeyRef, Site};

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
    member: ModuleMember<'w>,
    target: ModuleFile<'w>,
    source_analysis: ModuleAnalysis<'w>,
    target_analysis: ModuleAnalysis<'w>,
}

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
        MemberMove::new(*self, self.find_module_member(uri, position)?, target)?.edit()
    }

    /// The refusals of `move_member` that the written code of the modules shows, if `position` is at the definition of
    /// the member: unlike the search for its uses, they need no analysis of the programs.
    ///
    /// # Errors
    ///
    /// Returns the refusal.
    pub fn check_member_move(&self, uri: &Uri, position: Position, target: &Uri) -> Result<()> {
        match self.module_member_at(uri, position)? {
            Some(member) => MemberMove::new(*self, member, target)?.check_written_uses(),
            None => Ok(()),
        }
    }
}

impl<'w> MemberMove<'w> {
    fn new(analyzer: Analyzer<'w>, member: ModuleMember<'w>, target: &Uri) -> Result<Self> {
        let Some(target_file) = analyzer.workspace().file(target) else {
            return Err(EditRefusal::new(format!(
                "{} is no file of the workspace",
                target.label()
            )));
        };

        if target_file == member.module.source.file {
            return Err(EditRefusal::new(format!(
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

        let changes = self.change_files(self.member.find_uses(self.analyzer)?)?;

        Ok(self.analyzer.write_changes(&changes))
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

        self.analyzer.check_circles(&changes)?;

        Ok(changes)
    }

    /// Refuses a move for which the written code is reason enough.
    fn check_written_uses(&self) -> Result<()> {
        self.check_name_is_free()?;
        self.change_files(self.member.written_uses(self.analyzer)?)
            .map(|_| ())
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
                Some(location) => EditRefusal::at(location, reason),
                None => EditRefusal::new(reason),
            });
        }

        let other_use = self
            .analyzer
            .importing_files(target)
            .into_iter()
            .find_map(|file| {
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

        change.replacements = spans.iter().map(|&span| (span, name.to_owned())).collect();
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
}
