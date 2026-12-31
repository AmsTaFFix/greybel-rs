mod types;

use greybel_core::{Ast, ColumnSettings, NodeId, NodeKind, Position, Range, Span, UnaryOp};
use greybel_documents::Uri;
pub use types::{CallHierarchyCall, CallHierarchyItem};

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::ide::navigation::{ImportFlow, LinkScope};
use crate::ide::{Context, SymbolKind};
use crate::model::{DocumentIndex, Site};
use crate::types::FunctionRef;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Caller {
    document: DocumentIndex,
    function: Option<NodeId>,
}

impl<'w> Analyzer<'w> {
    #[must_use]
    pub fn prepare_call_hierarchy(&self, uri: &Uri, position: Position) -> Vec<CallHierarchyItem> {
        let mut items: Vec<CallHierarchyItem> = Vec::new();

        for (analysis, site) in self.functions_at(uri, position) {
            if let Some(item) = self.build_item(analysis, Caller::from_site(site))
                && !items.contains(&item)
            {
                items.push(item);
            }
        }

        items
    }

    #[must_use]
    pub fn incoming_calls(&self, uri: &Uri, position: Position) -> Vec<CallHierarchyCall> {
        let calls = self
            .functions_at(uri, position)
            .into_iter()
            .map(|(analysis, function)| self.incoming_calls_in(analysis, function, uri, position));

        Self::merge_program_calls(calls)
    }

    #[must_use]
    pub fn outgoing_calls(&self, uri: &Uri, position: Position) -> Vec<CallHierarchyCall> {
        let calls = self
            .functions_at(uri, position)
            .into_iter()
            .map(|(analysis, function)| self.outgoing_calls_in(analysis, function));

        Self::merge_program_calls(calls)
    }

    fn incoming_calls_in(
        self,
        analysis: &Analysis,
        function: Site,
        uri: &Uri,
        position: Position,
    ) -> Vec<CallHierarchyCall> {
        let Some(variable) = self.assigned_variable(analysis, function) else {
            return Vec::new();
        };
        let references = analysis.references();
        let mut slots = references.slots(variable).to_vec();

        if let Some(ast) = self.document_ast(analysis, variable.document) {
            Context::add_export_member_slots(ast, analysis, variable, &mut slots);
        }

        if slots.is_empty() {
            return self.member_incoming_calls(analysis, uri, position);
        }

        let mut calls: Vec<(Caller, Vec<Range>)> = Vec::new();

        for site in references.find_reference_sites(&slots) {
            if slots
                .iter()
                .any(|&slot| references.definition_sites(slot).contains(&site))
            {
                continue;
            }

            let Some(ast) = self.document_ast(analysis, site.document) else {
                continue;
            };

            if ast.span(site.node).is_empty() || Self::is_address(ast, site.node) {
                continue;
            }

            let caller = Caller {
                document: site.document,
                function: Self::outer_function(ast, site.node),
            };

            Self::add_call(&mut calls, caller, Self::range(ast, ast.span(site.node)));
        }

        self.build_calls(analysis, calls)
    }

    fn outgoing_calls_in(self, analysis: &Analysis, function: Site) -> Vec<CallHierarchyCall> {
        let Some(ast) = self.document_ast(analysis, function.document) else {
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
                Self::add_call(
                    &mut calls,
                    Caller::from_site(callee),
                    Self::range(ast, ast.span(node)),
                );
            }
        }

        self.build_calls(analysis, calls)
    }

    fn member_incoming_calls(
        self,
        analysis: &Analysis,
        uri: &Uri,
        position: Position,
    ) -> Vec<CallHierarchyCall> {
        let db = self.workspace().db();
        let definitions = self.definition(uri, position);
        let mut calls: Vec<(Caller, Vec<Range>)> = Vec::new();
        let references = self
            .reference_set(uri, position, ImportFlow::Value, LinkScope::Own)
            .locations;

        for location in Self::sort_locations(references) {
            if definitions.contains(&location) {
                continue;
            }

            let Some(document) = analysis
                .documents()
                .iter()
                .position(|file| *file.uri(db) == location.uri)
                .and_then(|index| DocumentIndex::try_from(index).ok())
            else {
                continue;
            };
            let Some(ast) = self.document_ast(analysis, document) else {
                continue;
            };
            let Some(offset) = ast
                .lines()
                .offset(location.range.start, ColumnSettings::default())
            else {
                continue;
            };
            let Some(&node) = ast.path_at(offset).last() else {
                continue;
            };

            if Self::is_address(ast, node) {
                continue;
            }

            let caller = Caller {
                document,
                function: Self::outer_function(ast, node),
            };

            Self::add_call(&mut calls, caller, location.range);
        }

        self.build_calls(analysis, calls)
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

    fn functions_at(self, uri: &Uri, position: Position) -> Vec<(&'w Analysis, Site)> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };

        self.entry_analyses(file)
            .into_iter()
            .flat_map(|(_, analysis, document)| {
                Self::functions_in(ast, analysis, document, offset)
                    .into_iter()
                    .map(move |function| (analysis, function))
            })
            .collect()
    }

    fn functions_in(
        ast: &Ast,
        analysis: &Analysis,
        document: DocumentIndex,
        offset: u32,
    ) -> Vec<Site> {
        for node in ast.path_at(offset).into_iter().rev() {
            if let NodeKind::Assignment(assignment) = ast.kind(node) {
                let variable = ast.span(assignment.variable);

                if variable.start <= offset
                    && offset <= variable.end
                    && matches!(ast.kind(assignment.init), NodeKind::Function(_))
                {
                    return vec![Site {
                        document,
                        node: assignment.init,
                    }];
                }
            }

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

    fn assigned_variable(self, analysis: &Analysis, function: Site) -> Option<Site> {
        let ast = self.document_ast(analysis, function.document)?;
        let start = ast.span(function.node).start;

        ast.path_at(start)
            .into_iter()
            .find_map(|node| match ast.kind(node) {
                NodeKind::Assignment(assignment) if assignment.init == function.node => {
                    Some(Site {
                        document: function.document,
                        node: assignment.variable,
                    })
                }
                _ => None,
            })
    }

    fn build_item(self, analysis: &Analysis, caller: Caller) -> Option<CallHierarchyItem> {
        let file = *analysis.documents().get(caller.document as usize)?;
        let db = self.workspace().db();
        let ast = file.parse(db).ast()?;
        let uri = file.uri(db).clone();

        let Some(function) = caller.function else {
            let end = u32::try_from(ast.source().len()).ok()?;

            return Some(CallHierarchyItem {
                name: uri.label(),
                kind: SymbolKind::File,
                range: ast
                    .lines()
                    .range(Span::new(0, end), ColumnSettings::default()),
                selection_range: ast.lines().range(Span::empty(0), ColumnSettings::default()),
                uri,
            });
        };
        let variable = self.assigned_variable(
            analysis,
            Site {
                document: caller.document,
                node: function,
            },
        );
        let (name, selection) = match variable {
            Some(variable) => (
                ast.slice(ast.span(variable.node)).to_owned(),
                Self::range(ast, ast.span(variable.node)),
            ),
            None => ("function".to_owned(), Self::range(ast, ast.span(function))),
        };

        Some(CallHierarchyItem {
            name,
            kind: SymbolKind::Function,
            range: Self::range(ast, ast.span(function)),
            selection_range: selection,
            uri,
        })
    }

    fn build_calls(
        self,
        analysis: &Analysis,
        calls: Vec<(Caller, Vec<Range>)>,
    ) -> Vec<CallHierarchyCall> {
        calls
            .into_iter()
            .filter_map(|(caller, ranges)| {
                Some(CallHierarchyCall {
                    item: self.build_item(analysis, caller)?,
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

    fn document_ast(self, analysis: &Analysis, document: DocumentIndex) -> Option<&'w Ast> {
        analysis
            .documents()
            .get(document as usize)?
            .parse(self.workspace().db())
            .ast()
            .map(|ast| &**ast)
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
    const fn from_site(site: Site) -> Self {
        Self {
            document: site.document,
            function: Some(site.node),
        }
    }
}
