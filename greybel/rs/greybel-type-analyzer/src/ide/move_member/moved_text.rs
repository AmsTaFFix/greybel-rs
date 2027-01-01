use greybel_core::{NodeId, Span};
use greybel_documents::SourceFile;
use greybel_symbols::names::{OUTER, SELF, SUPER};
use rustc_hash::FxHashMap;

use super::file_changes::NewImport;
use super::module_file::{ModuleFile, defined_names, is_variable};
use super::{MemberMove, Result};
use crate::annotation::type_name_uses;

/// The lines of the member with the names that they need in the target.
pub(super) struct MovedText<'w> {
    pub text: String,
    /// The modules that the text names, the target left out.
    pub modules: Vec<NewImport<'w>>,
}

pub(super) struct MovedTextBuilder<'a, 'w> {
    member_move: &'a MemberMove<'w>,
    names: Vec<(Span, &'w str)>,
    modules: Vec<NewImport<'w>>,
}

impl<'a, 'w> MovedTextBuilder<'a, 'w> {
    pub(super) fn new(member_move: &'a MemberMove<'w>) -> Self {
        Self {
            member_move,
            names: Vec::new(),
            modules: Vec::new(),
        }
    }

    pub(super) fn build(mut self, own_uses: &[Span]) -> Result<MovedText<'w>> {
        self.add_variables(own_uses)?;
        self.add_types()?;

        let member = &self.member_move.member;

        Ok(MovedText {
            text: member
                .lines
                .replace_names(member.module.source.ast, self.names),
            modules: self.modules,
        })
    }

    /// Adds the module of `file`, known as `name` in the source, and returns its name in the target.
    fn add_module(&mut self, file: SourceFile, name: &'w str, path: Option<&'w str>) -> &'w str {
        let target = &self.member_move.target;

        if file == target.source.file {
            return target.name;
        }

        if !self.modules.iter().any(|module| module.target == file) {
            self.modules.push(NewImport {
                name,
                target: file,
                uri: file.uri(self.member_move.analyzer.workspace().db()),
                path,
            });
        }

        target
            .source
            .binding_of(file)
            .map_or(name, |binding| binding.name)
    }

    fn add_variables(&mut self, own_uses: &[Span]) -> Result<()> {
        let MemberMove { member, target, .. } = self.member_move;
        let source = &member.module.source;
        let ast = source.ast;
        let locals = defined_names(ast, ast.descendants(member.statement));
        let file_variables = defined_names(ast, ast.body().iter().copied());
        let has_name =
            |names: &[(&str, Span)], name: &str| names.iter().any(|&(defined, _)| defined == name);
        let variables: Vec<NodeId> = ast
            .descendants(member.statement)
            .filter(|&node| is_variable(ast, node))
            .collect();

        for node in variables {
            let (span, name) = (ast.span(node), ast.name(node).unwrap_or_default());

            if [SELF, SUPER, OUTER].contains(&name) {
                return Err(source.refusal(span, format!("the member uses `{name}`")));
            }

            let new_name = if own_uses.contains(&span) {
                target.name
            } else if has_name(&locals, name) {
                continue;
            } else if name == member.module.name {
                self.add_module(source.file, name, None)
            } else if let Some(binding) = source.binding_named(name) {
                self.add_module(binding.target, binding.name, Some(binding.path))
            } else if has_name(&file_variables, name) {
                return Err(source.refusal(
                    span,
                    format!("the member uses `{name}`, a variable of its file"),
                ));
            } else {
                continue;
            };

            if let Some(&(_, local)) = locals.iter().find(|&&(local, _)| local == new_name) {
                return Err(source.refusal(
                    local,
                    format!("the member has a variable with the name of the module `{new_name}`"),
                ));
            }

            if new_name != name {
                self.names.push((span, new_name));
            }
        }

        Ok(())
    }

    fn add_types(&mut self) -> Result<()> {
        let MemberMove {
            analyzer,
            member,
            target,
            ..
        } = self.member_move;
        let source = &member.module.source;

        for (name, file, span) in self.named_types() {
            let other = self
                .member_move
                .target_analysis
                .type_file(name)
                .filter(|&other| other != file);

            if other.is_some() {
                return Err(source.refusal(
                    span,
                    format!("`{}` knows another type `{name}`", target.name),
                ));
            }

            if file == source.file {
                self.add_module(file, member.module.name, None);
            } else if let Some(binding) = source.binding_of(file) {
                self.add_module(file, binding.name, Some(binding.path));
            } else {
                self.add_module(file, ModuleFile::new(*analyzer, file)?.name, None);
            }
        }

        Ok(())
    }

    /// The types in the annotations of the member, each with its file and its first use.
    fn named_types(&self) -> Vec<(&'w str, SourceFile, Span)> {
        let MemberMove {
            member,
            source_analysis,
            ..
        } = self.member_move;
        let source = &member.module.source;
        let mut files: FxHashMap<&str, SourceFile> = source
            .bindings
            .iter()
            .map(|binding| (binding.name, binding.target))
            .collect();

        files.extend(source_analysis.visible_types());

        let mut types: Vec<(&str, SourceFile, Span)> = files
            .into_iter()
            .filter_map(|(name, file)| {
                let span = type_name_uses(source.ast, name)
                    .into_iter()
                    .find(|&span| member.contains(span))?;

                Some((name, file, span))
            })
            .collect();

        types.sort_by_key(|&(_, _, span)| span.start);

        types
    }
}
