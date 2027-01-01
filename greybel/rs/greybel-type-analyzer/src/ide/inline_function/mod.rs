mod effects;
mod precedence;
mod rendering;
mod shape;
mod wrapper;

use effects::Evaluation;
use greybel_core::{Ast, NodeId, NodeKind, Position, Span, UnaryOp};
use greybel_documents::{SourceFile, Uri};
use rendering::{Parentheses, Renderer};
use rustc_hash::{FxHashMap, FxHashSet};
use shape::{code_shape, expected_shape};
use wrapper::{Wrapper, parents_below};

use super::module_edit::{
    Binding, EditRefusal, FileChanges, ImportingFile, ModuleFile, NewImport, Result, Uses,
    defined_names, is_variable,
};
use crate::analyzer::Analyzer;
use crate::annotation::type_name_uses;
use crate::database::CommentSource;
use crate::ide::WorkspaceEdit;

impl Analyzer<'_> {
    /// The edit that replaces every call of the function at `position`, a member of a module, by its body and deletes the
    /// function with the comment directly above. The body has to be one `return` of an expression or one call.
    ///
    /// # Errors
    ///
    /// Refuses an edit that could change what the program does.
    pub fn inline_function(&self, uri: &Uri, position: Position) -> Result<WorkspaceEdit> {
        let wrapper = Wrapper::new(*self, self.find_module_member(uri, position)?)?;

        Inlining::new(*self, &wrapper, false).change_files(wrapper.member.written_uses(*self)?)?;
        wrapper.check_type(*self)?;

        let uses = wrapper.member.find_uses(*self)?;
        let changes = Inlining::new(*self, &wrapper, true).change_files(uses)?;

        Ok(self.write_changes(&changes))
    }

    /// The refusals of `inline_function` that the written code shows, if `position` is at the definition of the
    /// function: unlike the search for its uses, they need no analysis of the programs.
    ///
    /// # Errors
    ///
    /// Returns the refusal.
    pub fn check_function_inline(&self, uri: &Uri, position: Position) -> Result<()> {
        let Some(member) = self.module_member_at(uri, position)? else {
            return Ok(());
        };
        let wrapper = Wrapper::new(*self, member)?;

        Inlining::new(*self, &wrapper, false)
            .change_files(wrapper.member.written_uses(*self)?)
            .map(|_| ())
    }
}

/// A call of the function, or a read of its name, which calls it as well.
#[derive(Debug, Clone)]
struct FunctionUse {
    node: NodeId,
    parent: NodeId,
    arguments: Vec<NodeId>,
    is_statement: bool,
}

struct Inlining<'a, 'w> {
    analyzer: Analyzer<'w>,
    wrapper: &'a Wrapper<'w>,
    /// Whether to look at the types of values. Without them only what is wrong for every type is refused.
    has_types: bool,
}

impl<'a, 'w> Inlining<'a, 'w> {
    fn new(analyzer: Analyzer<'w>, wrapper: &'a Wrapper<'w>, has_types: bool) -> Self {
        Self {
            analyzer,
            wrapper,
            has_types,
        }
    }

    fn change_files(&self, mut files: Uses<'w>) -> Result<Vec<FileChanges<'w>>> {
        let member = &self.wrapper.member;
        let source = &member.module.source;

        files
            .entry(source.uri)
            .or_insert_with(|| (source.clone(), Vec::new()));

        let mut changes = Vec::new();

        for (file, mut spans) in files.into_values() {
            if file.file == source.file {
                let own = spans
                    .iter()
                    .find(|&&span| contains_use(file.ast, self.wrapper.function, span));

                if let Some(&span) = own {
                    return Err(file.refusal(span, format!("`{}` calls itself", member.name)));
                }

                spans.retain(|&span| !member.contains(span));
            }

            changes.push(self.change_file(&file, &spans)?);
        }

        // New imports make no circle: each file imported the module of the function, which has them already.
        Ok(changes)
    }

    /// The changes in `file`, where `spans` are the places of the name of the module before that of the function.
    fn change_file(&self, file: &ImportingFile<'w>, spans: &[Span]) -> Result<FileChanges<'w>> {
        let mut change = FileChanges::new(file.clone());
        let uses = self.find_function_uses(file, spans)?;
        let names = if uses.is_empty() {
            FxHashMap::default()
        } else {
            self.check_names(file)?;
            self.name_modules(&mut change)?
        };

        for function_use in uses.values() {
            self.check_arguments(file, function_use)?;
        }

        if file.file == self.wrapper.member.module.source.file {
            change.removal = Some(self.wrapper.member.lines);
        }

        let renderer = Renderer {
            file,
            wrapper: self.wrapper,
            uses: &uses,
            names: &names,
        };
        let ast = self.replace_uses(&mut change, &renderer)?;

        change.old_imports = self.find_obsolete_imports(file, &ast);

        Ok(change)
    }

    /// Writes the replacements into `change` and returns the syntax of the new text, once that has the expected shape.
    fn replace_uses(
        &self,
        change: &mut FileChanges<'w>,
        renderer: &Renderer<'_, 'w>,
    ) -> Result<Ast> {
        let file = renderer.file;
        let options = self
            .analyzer
            .workspace()
            .options()
            .parser_options(&file.uri.label());
        let parse = |text: String| Ast::parse(&text, options.clone());

        if let Err(error) = parse(file.ast.source().to_owned()) {
            return Err(EditRefusal::new(format!(
                "{} has a syntax error: {error}",
                file.uri.label()
            )));
        }

        let removed = change
            .removal
            .is_some()
            .then_some(self.wrapper.member.statement);
        let expected = expected_shape(renderer, removed);

        for parentheses in [Parentheses::WhereNeeded, Parentheses::Always] {
            change.replacements = renderer.replace_uses(parentheses);

            if let Ok(ast) = parse(change.edited_code())
                && code_shape(&ast) == expected
            {
                return Ok(ast);
            }
        }

        let place = renderer
            .uses
            .values()
            .map(|function_use| file.ast.span(function_use.node))
            .min_by_key(|span| span.start)
            .unwrap_or(Span::empty(0));

        Err(file.refusal(
            place,
            format!(
                "the code of `{}` can't stand in the place of each call in this file",
                self.wrapper.member.name
            ),
        ))
    }

    fn find_function_uses(
        &self,
        file: &ImportingFile<'w>,
        spans: &[Span],
    ) -> Result<FxHashMap<Span, FunctionUse>> {
        let ast = file.ast;
        let name = self.wrapper.member.name;
        let parents = parents_below(ast, ast.root());
        let mut members: Vec<(Span, NodeId)> = Vec::new();

        for node in ast.descendants(ast.root()) {
            if let NodeKind::Member(member) = ast.kind(node)
                && spans.contains(&ast.span(member.base))
                && ast.text(member.identifier) == Some(name)
            {
                members.push((ast.span(member.base), node));
            }
        }

        let mut uses = FxHashMap::default();

        for &span in spans {
            let Some(&(_, member)) = members.iter().find(|&&(base, _)| base == span) else {
                return Err(file.refusal(
                    span,
                    format!("`{name}` is used through its name in quotation marks"),
                ));
            };
            let function_use = self.read_use(file, member, &parents)?;

            uses.insert(ast.span(function_use.node), function_use);
        }

        Ok(uses)
    }

    fn read_use(
        &self,
        file: &ImportingFile<'w>,
        member: NodeId,
        parents: &FxHashMap<NodeId, NodeId>,
    ) -> Result<FunctionUse> {
        let ast = file.ast;
        let name = self.wrapper.member.name;
        let refuse = |reason: String| Err(file.refusal(ast.span(member), reason));
        let parent = parents.get(&member).copied();
        let (node, arguments) = match parent.map(|parent| (parent, ast.kind(parent))) {
            Some((call, NodeKind::Call(data))) if data.base == member => {
                if data.optional {
                    return refuse(format!("`{name}` is called with `?.`"));
                }

                (call, ast.list(data.arguments).to_vec())
            }
            Some((_, NodeKind::Unary(unary)))
                if matches!(unary.operator, UnaryOp::AddressOf | UnaryOp::New) =>
            {
                return refuse(format!("`{name}` is handed on as a value"));
            }
            Some((_, NodeKind::Isa(isa))) if isa.right == member => {
                return refuse(format!("`{name}` is handed on as a value"));
            }
            Some((_, NodeKind::Assignment(assignment))) if assignment.variable == member => {
                return refuse(format!("`{name}` is replaced here"));
            }
            _ => (member, Vec::new()),
        };

        if matches!(ast.kind(member), NodeKind::Member(data) if data.optional) {
            return refuse(format!("`{name}` is called with `?.`"));
        }

        let span = ast.span(node);

        if arguments.len() > self.wrapper.parameters.len() {
            return refuse(format!(
                "`{name}` gets more arguments than it has parameters"
            ));
        }

        if let Some(comment) = ast
            .comments
            .iter()
            .find(|comment| span.start <= comment.span.start && comment.span.end <= span.end)
        {
            return Err(file.refusal(comment.span, "a comment stands in the call"));
        }

        let parent = parents.get(&node).copied().unwrap_or(ast.root());
        let is_statement = match ast.kind(parent) {
            NodeKind::CallStatement(_) | NodeKind::Chunk(_) | NodeKind::ElseClause(_) => true,
            NodeKind::Function(function) => ast.list(function.body).contains(&node),
            NodeKind::IfClause(clause) => clause.condition != node,
            NodeKind::While(statement) => statement.condition != node,
            NodeKind::For(statement) => statement.sequence != node,
            _ => false,
        };

        if !is_statement && !self.wrapper.has_result {
            return refuse(format!("`{name}` returns nothing, and its result is used"));
        }

        if is_statement && self.wrapper.has_result && !self.wrapper.is_call() {
            return refuse(format!(
                "the result of `{name}` isn't used, and its expression is no call"
            ));
        }

        Ok(FunctionUse {
            node,
            parent,
            arguments,
            is_statement,
        })
    }

    /// A name of the expression must mean the same in `file`.
    fn check_names(&self, file: &ImportingFile<'w>) -> Result<()> {
        let module = &self.wrapper.member.module;
        let is_own = file.file == module.source.file;
        let nodes = file
            .ast
            .nodes()
            .iter()
            .map(|(node, _)| node)
            .filter(|&node| {
                !(is_own
                    && matches!(file.ast.kind(node), NodeKind::Assignment(assignment)
                        if assignment.variable == module.declaration))
            });
        let variables = defined_names(file.ast, nodes);

        for name in self.wrapper.names_in(file) {
            if let Some(&(_, span)) = variables.iter().find(|&&(variable, _)| variable == name) {
                return Err(file.refusal(
                    span,
                    format!("a variable would take the place of the `{name}` in the function"),
                ));
            }

            let other_module = file
                .binding_named(name)
                .filter(|_| self.wrapper.free_names.contains(&name));

            if let Some(binding) = other_module {
                return Err(file.refusal(
                    file.ast.span(binding.node),
                    format!("an import would take the place of the `{name}` in the function"),
                ));
            }
        }

        Ok(())
    }

    /// The names in the file of `change` of the modules that the expression uses. Adds the missing imports.
    fn name_modules(&self, change: &mut FileChanges<'w>) -> Result<FxHashMap<SourceFile, &'w str>> {
        let mut names = FxHashMap::default();

        for module in &self.wrapper.modules {
            let name = if module.target == change.file.file {
                ModuleFile::new(self.analyzer, module.target)?.name
            } else if let Some(binding) = change.file.binding_of(module.target) {
                binding.name
            } else {
                change.add_import(NewImport {
                    name: module.name,
                    target: module.target,
                    uri: module.target.uri(self.analyzer.workspace().db()),
                    path: module.path,
                })?;

                module.name
            };

            names.insert(module.target, name);
        }

        Ok(names)
    }

    fn check_arguments(&self, file: &ImportingFile<'w>, function_use: &FunctionUse) -> Result<()> {
        let evaluation = |file: &ImportingFile<'w>| {
            let types = if self.has_types {
                self.analyzer.file_analysis(file.file)
            } else {
                None
            };

            Evaluation::new(file.clone(), types)
        };
        let body = evaluation(&self.wrapper.member.module.source)
            .events(self.wrapper.expression, &self.wrapper.parameters);

        evaluation(file).check_arguments(&body, self.wrapper, function_use)
    }

    /// The imports of `file` that its new code `ast` doesn't use any more.
    fn find_obsolete_imports(&self, file: &ImportingFile<'w>, ast: &Ast) -> Vec<Binding<'w>> {
        let db = self.analyzer.workspace().db();
        let imported_names: FxHashSet<NodeId> = ast
            .nodes()
            .iter()
            .filter_map(|(_, node)| match &node.kind {
                NodeKind::Import(import) => Some(import.name),
                _ => None,
            })
            .collect();

        file.bindings
            .iter()
            .filter(|binding| {
                let blocks = &binding.target.comments(db).blocks;
                let types: Vec<&str> = blocks
                    .iter()
                    .flat_map(|block| {
                        let types = block.doc.types.iter().map(|ty| ty.name.as_str());
                        let aliases = block.doc.aliases.iter().map(|alias| alias.name.as_str());

                        types.chain(aliases)
                    })
                    .collect();
                let is_used = ast.nodes().iter().any(|(node, _)| {
                    !imported_names.contains(&node)
                        && is_variable(ast, node)
                        && ast.name(node) == Some(binding.name)
                }) || types
                    .iter()
                    .chain([&binding.name])
                    .any(|name| !type_name_uses(ast, name).is_empty());

                !is_used && file.uses_binding(binding, &types, |_| true)
            })
            .copied()
            .collect()
    }
}

fn contains_use(ast: &Ast, node: NodeId, span: Span) -> bool {
    let outer = ast.span(node);

    outer.start <= span.start && span.end <= outer.end
}
