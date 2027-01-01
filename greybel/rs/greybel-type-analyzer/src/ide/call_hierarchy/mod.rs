mod types;

use greybel_core::{Ast, NodeId, NodeKind, Position, Range, Span, UnaryOp};
use greybel_documents::{SourceFile, Uri};
use rustc_hash::{FxHashMap, FxHashSet};
pub use types::{CallHierarchyCall, CallHierarchyItem};

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::ide::SymbolKind;
use crate::ide::navigation::{ImportFlow, LinkScope};
use crate::member_access::MemberAccess;
use crate::model::{DocumentIndex, Site};
use crate::types::FunctionRef;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Caller {
    file: SourceFile,
    function: Option<NodeId>,
}

impl<'w> Analyzer<'w> {
    #[must_use]
    pub fn prepare_call_hierarchy(&self, uri: &Uri, position: Position) -> Vec<CallHierarchyItem> {
        self.functions_at(uri, position)
            .into_iter()
            .filter_map(|(file, function)| self.build_item(Caller::from_function(file, function)))
            .collect()
    }

    /// The references to the functions at `position` that call them or hand them on, by the function around each.
    #[must_use]
    pub fn incoming_calls(&self, uri: &Uri, position: Position) -> Vec<CallHierarchyCall> {
        let db = self.workspace().db();
        let mut sites: FxHashSet<(SourceFile, NodeId)> = FxHashSet::default();

        for (file, function) in self.functions_at(uri, position) {
            let Some(ast) = self.file_ast(file) else {
                continue;
            };
            let Some(variable) = Self::assigned_variable(ast, function) else {
                continue;
            };
            let name = Self::name_span(ast, variable);
            // The generated `create` of a class has no name in the code to start from, only the use at `position`.
            let (uri, position) = if name.is_empty() {
                (uri, position)
            } else {
                (file.uri(db), Self::range(ast, name).start)
            };

            sites.extend(
                self.reference_set(uri, position, ImportFlow::Value, LinkScope::Own)
                    .sites,
            );
        }

        let mut file_sites: FxHashMap<SourceFile, Vec<NodeId>> = FxHashMap::default();

        for (file, node) in sites {
            file_sites.entry(file).or_default().push(node);
        }

        let mut files: Vec<(SourceFile, Vec<NodeId>)> = file_sites.into_iter().collect();

        files.sort_by(|(a, _), (b, _)| a.uri(db).cmp(b.uri(db)));

        let mut calls: Vec<(Caller, Vec<Range>)> = Vec::new();

        for (file, nodes) in files {
            let Some(ast) = self.file_ast(file) else {
                continue;
            };
            let other_uses = Self::collect_other_uses(ast);
            let mut spans: Vec<(Span, NodeId)> = nodes
                .into_iter()
                .filter(|node| !other_uses.contains(node))
                .map(|node| (MemberAccess::name_span(ast, node), node))
                .filter(|(span, _)| !span.is_empty())
                .collect();

            spans.sort_by_key(|(span, _)| (span.start, span.end));
            spans.dedup_by_key(|(span, _)| *span);

            for (span, node) in spans {
                let caller = Caller {
                    file,
                    function: Self::outer_function(ast, node),
                };

                Self::add_call(&mut calls, caller, Self::range(ast, span));
            }
        }

        self.build_calls(calls)
    }

    #[must_use]
    pub fn outgoing_calls(&self, uri: &Uri, position: Position) -> Vec<CallHierarchyCall> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };
        let calls = self
            .type_analyses(file)
            .into_iter()
            .flat_map(|(_, analysis, document)| {
                Self::functions_in(ast, analysis, document, offset)
                    .into_iter()
                    .map(move |function| self.outgoing_calls_in(analysis, function))
            });

        Self::merge_program_calls(calls)
    }

    fn outgoing_calls_in(self, analysis: &Analysis, function: Site) -> Vec<CallHierarchyCall> {
        let Some(ast) = analysis
            .documents()
            .get(function.document as usize)
            .and_then(|&file| self.file_ast(file))
        else {
            return Vec::new();
        };
        let NodeKind::Function(body) = ast.kind(function.node) else {
            return Vec::new();
        };
        let mut nodes = Vec::new();

        for &statement in ast.list(body.body) {
            Self::collect_outside_functions(ast, statement, &mut nodes);
        }

        let mut calls: Vec<(Caller, Vec<Range>)> = Vec::new();

        for node in nodes {
            let site = Site {
                document: function.document,
                node,
            };

            let references = analysis.references();
            let is_definition = references
                .slots(site)
                .iter()
                .any(|&slot| references.definition_sites(slot).contains(&site));

            if is_definition || Self::is_address(ast, node) {
                continue;
            }

            for callee in Self::callees(analysis, ast, site) {
                let Some(&file) = analysis.documents().get(callee.document as usize) else {
                    continue;
                };

                Self::add_call(
                    &mut calls,
                    Caller::from_function(file, callee.node),
                    Self::range(ast, ast.span(node)),
                );
            }
        }

        self.build_calls(calls)
    }

    /// Nodes that name a member or a variable without calling its function: what an assignment, an import or a
    /// `module.exports` entry names, the key of a map entry or of a `hasIndex`, and a bare `@name`.
    fn collect_other_uses(ast: &Ast) -> FxHashSet<NodeId> {
        let mut uses = FxHashSet::default();

        for (id, node) in ast.nodes().iter() {
            match &node.kind {
                NodeKind::Assignment(assignment) => {
                    uses.insert(assignment.variable);
                    uses.insert(Self::name_node(ast, assignment.variable));

                    if Self::is_module_exports(ast, assignment.variable) {
                        uses.extend(Self::exported_names(ast, assignment.init));
                    }
                }
                NodeKind::Import(_) => uses.extend(ast.descendants(id)),
                NodeKind::MapEntry(entry)
                    if matches!(ast.kind(entry.key), NodeKind::Literal(_)) =>
                {
                    uses.insert(entry.key);
                }
                NodeKind::Call(_) => uses.extend(MemberAccess::from_node(ast, id).map(|it| it.key)),
                NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => {
                    uses.insert(unary.argument);
                }
                _ => {}
            }
        }

        uses
    }

    fn is_module_exports(ast: &Ast, variable: NodeId) -> bool {
        matches!(
            ast.kind(variable),
            NodeKind::Member(member)
                if ast.name(member.base) == Some("module")
                    && ast.name(member.identifier) == Some("exports")
        )
    }

    /// The names `f` and `A.f` that the entries `"key": @f` and `"key": @A.f` of the map at `node` export.
    fn exported_names(ast: &Ast, node: NodeId) -> Vec<NodeId> {
        let NodeKind::Map(map) = ast.kind(node) else {
            return Vec::new();
        };

        ast.list(map.fields)
            .iter()
            .filter_map(|&field| {
                let NodeKind::MapEntry(entry) = ast.kind(field) else {
                    return None;
                };

                match ast.kind(entry.value) {
                    NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => {
                        Some(Self::name_node(ast, unary.argument))
                    }
                    _ => None,
                }
            })
            .collect()
    }

    /// The node that names what `variable` assigns: `f` in `A.f` and `"f"` in `A["f"]`.
    fn name_node(ast: &Ast, variable: NodeId) -> NodeId {
        MemberAccess::from_node(ast, variable).map_or(variable, |access| access.key)
    }

    fn name_span(ast: &Ast, variable: NodeId) -> Span {
        MemberAccess::name_span(ast, Self::name_node(ast, variable))
    }

    fn merge_program_calls(
        programs: impl Iterator<Item = Vec<CallHierarchyCall>>,
    ) -> Vec<CallHierarchyCall> {
        let mut calls: Vec<CallHierarchyCall> = Vec::new();

        for call in programs.flatten() {
            let Some(entry) = calls.iter_mut().find(|entry| entry.item == call.item) else {
                calls.push(call);

                continue;
            };

            for range in call.ranges {
                if !entry.ranges.contains(&range) {
                    entry.ranges.push(range);
                }
            }
        }

        calls
    }

    /// The function that is defined at `position`, or those that a use there can call.
    fn functions_at(self, uri: &Uri, position: Position) -> Vec<(SourceFile, NodeId)> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };

        if let Some(function) = Self::defined_function(ast, offset) {
            return vec![(file, function)];
        }

        let mut functions = Vec::new();

        for (_, analysis, document) in self.type_analyses(file) {
            for function in Self::functions_in(ast, analysis, document, offset) {
                let Some(&file) = analysis.documents().get(function.document as usize) else {
                    continue;
                };

                if !functions.contains(&(file, function.node)) {
                    functions.push((file, function.node));
                }
            }
        }

        functions
    }

    fn defined_function(ast: &Ast, offset: u32) -> Option<NodeId> {
        ast.path_at(offset)
            .into_iter()
            .rev()
            .find_map(|node| match ast.kind(node) {
                NodeKind::Assignment(assignment) => {
                    let variable = ast.span(assignment.variable);

                    (variable.start <= offset
                        && offset <= variable.end
                        && matches!(ast.kind(assignment.init), NodeKind::Function(_)))
                    .then_some(assignment.init)
                }
                NodeKind::Function(_) if ast.span(node).start == offset => Some(node),
                _ => None,
            })
    }

    fn functions_in(
        ast: &Ast,
        analysis: &Analysis,
        document: DocumentIndex,
        offset: u32,
    ) -> Vec<Site> {
        if let Some(node) = Self::defined_function(ast, offset) {
            return vec![Site { document, node }];
        }

        for node in ast.path_at(offset).into_iter().rev() {
            let callees = Self::callees(analysis, ast, Site { document, node });

            if !callees.is_empty() {
                return callees;
            }
        }

        Vec::new()
    }

    fn callees(analysis: &Analysis, ast: &Ast, site: Site) -> Vec<Site> {
        let model = analysis.model();
        let slots = analysis.references().slots(site);
        let mut callees = Vec::new();

        for slot in Self::dispatch_slots(analysis, site.document, ast, site.node, slots) {
            let Some(ty) = model.known_slot_type(slot) else {
                continue;
            };
            let bodies = analysis
                .types()
                .function_refs(ty)
                .filter_map(|function| match function {
                    FunctionRef::Body(id) => Some(model.function(id).site),
                    _ => None,
                });

            for body in bodies {
                if !callees.contains(&body) {
                    callees.push(body);
                }
            }
        }

        callees
    }

    fn assigned_variable(ast: &Ast, function: NodeId) -> Option<NodeId> {
        ast.path_at(ast.span(function).start)
            .into_iter()
            .find_map(|node| match ast.kind(node) {
                NodeKind::Assignment(assignment) if assignment.init == function => {
                    Some(assignment.variable)
                }
                _ => None,
            })
    }

    fn build_item(self, caller: Caller) -> Option<CallHierarchyItem> {
        let ast = self.file_ast(caller.file)?;
        let uri = caller.file.uri(self.workspace().db()).clone();

        let Some(function) = caller.function else {
            let end = u32::try_from(ast.source().len()).ok()?;

            return Some(CallHierarchyItem {
                name: uri.label(),
                kind: SymbolKind::File,
                range: Self::range(ast, Span::new(0, end)),
                selection_range: Self::range(ast, Span::empty(0)),
                uri,
            });
        };
        let (name, selection) = match Self::assigned_variable(ast, function) {
            Some(variable) => (
                ast.slice(ast.span(variable)).to_owned(),
                Self::name_span(ast, variable),
            ),
            None => ("function".to_owned(), ast.span(function)),
        };

        Some(CallHierarchyItem {
            name,
            kind: SymbolKind::Function,
            range: Self::range(ast, ast.span(function)),
            selection_range: Self::range(ast, selection),
            uri,
        })
    }

    fn build_calls(self, calls: Vec<(Caller, Vec<Range>)>) -> Vec<CallHierarchyCall> {
        calls
            .into_iter()
            .filter_map(|(caller, ranges)| {
                Some(CallHierarchyCall {
                    item: self.build_item(caller)?,
                    ranges,
                })
            })
            .collect()
    }

    fn add_call(calls: &mut Vec<(Caller, Vec<Range>)>, caller: Caller, range: Range) {
        match calls.iter_mut().find(|(entry, _)| *entry == caller) {
            Some((_, ranges)) => ranges.push(range),
            None => calls.push((caller, vec![range])),
        }
    }

    fn file_ast(self, file: SourceFile) -> Option<&'w Ast> {
        file.parse(self.workspace().db()).ast().map(|ast| &**ast)
    }

    fn collect_outside_functions(ast: &Ast, root: NodeId, nodes: &mut Vec<NodeId>) {
        let mut descendants = ast.descendants(root);

        while let Some(node) = descendants.next() {
            match ast.kind(node) {
                NodeKind::Function(_) => descendants.skip_children(),
                NodeKind::Identifier(_) | NodeKind::Member(_) | NodeKind::Index(_) => {
                    nodes.push(node);
                }
                _ => {}
            }
        }
    }

    fn outer_function(ast: &Ast, node: NodeId) -> Option<NodeId> {
        ast.path_at(ast.span(node).start)
            .into_iter()
            .rev()
            .find(|&candidate| {
                candidate != node && matches!(ast.kind(candidate), NodeKind::Function(_))
            })
    }

    fn is_address(ast: &Ast, node: NodeId) -> bool {
        ast.path_at(ast.span(node).start).windows(2).any(|pair| {
            pair[1] == node
                && matches!(
                    ast.kind(pair[0]),
                    NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf
                )
        })
    }
}

impl Caller {
    const fn from_function(file: SourceFile, function: NodeId) -> Self {
        Self {
            file,
            function: Some(function),
        }
    }
}
