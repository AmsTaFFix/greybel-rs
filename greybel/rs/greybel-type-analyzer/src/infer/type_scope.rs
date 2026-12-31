use greybel_core::syntax::greybel::Class;
use greybel_core::{Ast, NodeId, NodeKind, Span, UnaryOp};
use greybel_documents::ImportKind;
use greybel_library::Library;
use greybel_symbols::contextual_keywords::CREATE;
use rustc_hash::FxHashSet;

use super::{Document, Inference};
use crate::annotation::type_name_uses;
use crate::diagnostic::DiagnosticKind;
use crate::model::{DocumentIndex, Site, TypeName, TypeNameId, TypeNameKind, TypeReach};
use crate::types::TypeId;

impl Inference<'_> {
    /// Computes transitive include/import visibility, including containing files.
    /// Include reach takes precedence; internal library names remain library-private.
    pub(super) fn type_visibility(documents: &[Document<'_>]) -> Vec<Vec<Option<TypeReach>>> {
        let count = documents.len();
        let mut includers: Vec<Vec<usize>> = vec![Vec::new(); count];

        for (document, source) in documents.iter().enumerate() {
            for &(kind, target) in source.dependencies.values() {
                if matches!(kind, ImportKind::Include | ImportKind::IncludeOnce) {
                    includers[target as usize].push(document);
                }
            }
        }

        let is_internal: Vec<bool> = documents
            .iter()
            .map(|document| Library::is_module(&document.uri) && !Library::is_public(&document.uri))
            .collect();

        (0..count)
            .map(|viewer| {
                let mut is_root = vec![false; count];
                let mut stack = vec![viewer];

                is_root[viewer] = true;
                while let Some(document) = stack.pop() {
                    for &includer in &includers[document] {
                        if !std::mem::replace(&mut is_root[includer], true) {
                            stack.push(includer);
                        }
                    }
                }

                let is_included = Self::reach_from(documents, is_root.clone(), |kind| {
                    matches!(
                        kind,
                        ImportKind::Include | ImportKind::IncludeOnce | ImportKind::TypeInclude
                    )
                });
                let is_reached = Self::reach_from(documents, is_root, |_| true);
                let is_library = Library::is_module(&documents[viewer].uri);

                is_reached
                    .into_iter()
                    .zip(is_included)
                    .zip(&is_internal)
                    .map(|((is_reached, is_included), &is_internal)| {
                        if !is_reached || (is_internal && !is_library) {
                            None
                        } else if is_included {
                            Some(TypeReach::Include)
                        } else {
                            Some(TypeReach::Import)
                        }
                    })
                    .collect()
            })
            .collect()
    }

    fn reach_from(
        documents: &[Document<'_>],
        mut is_reached: Vec<bool>,
        follows: impl Fn(ImportKind) -> bool,
    ) -> Vec<bool> {
        let mut stack: Vec<usize> = (0..documents.len())
            .filter(|&index| is_reached[index])
            .collect();

        while let Some(document) = stack.pop() {
            for &(kind, target) in documents[document].dependencies.values() {
                if follows(kind) && !std::mem::replace(&mut is_reached[target as usize], true) {
                    stack.push(target as usize);
                }
            }
        }

        is_reached
    }

    pub(super) fn insert_type_name(
        &mut self,
        document: DocumentIndex,
        name: String,
        kind: TypeNameKind,
        span: Span,
    ) -> TypeNameId {
        self.model.type_scope_mut().insert(TypeName {
            name,
            kind,
            document,
            span,
            map: None,
            ty: None,
        })
    }

    pub(super) fn declare_statement_types(&mut self) {
        for index in 0..self.program.documents.len() {
            let document =
                DocumentIndex::try_from(index).expect("value fits the target integer type");
            let ast = self.program.ast(document);

            for (node, data) in ast.nodes().iter() {
                if let NodeKind::Class(class) = &data.kind
                    && let Some(instance) = Self::find_create_instance(ast, class)
                {
                    self.declarations.class_create_sites.insert(Site {
                        document,
                        node: instance,
                    });
                }

                let (name, kind) = match &data.kind {
                    NodeKind::Enum(enumeration) => {
                        let NodeKind::Assignment(assignment) = ast.kind(enumeration.assignment)
                        else {
                            continue;
                        };

                        (assignment.variable, TypeNameKind::Enum)
                    }
                    NodeKind::Class(class) if !class.is_anonymous => {
                        (class.name, TypeNameKind::Class)
                    }
                    _ => continue,
                };
                let Some(text) = ast.name(name) else {
                    continue;
                };
                let id = self.insert_type_name(document, text.to_owned(), kind, ast.span(name));

                self.declarations
                    .statement_types
                    .insert(Site { document, node }, id);
            }
        }
    }

    fn find_create_instance(ast: &Ast, class: &Class) -> Option<NodeId> {
        ast.list(class.statements).iter().find_map(|&statement| {
            let NodeKind::Assignment(assignment) = ast.kind(statement) else {
                return None;
            };
            let NodeKind::Member(member) = ast.kind(assignment.variable) else {
                return None;
            };
            let NodeKind::Function(function) = ast.kind(assignment.init) else {
                return None;
            };

            if ast.name(member.identifier) != Some(CREATE) || !ast.span(assignment.init).is_empty()
            {
                return None;
            }

            let &[statement] = ast.list(function.body) else {
                return None;
            };
            let NodeKind::Return(statement) = ast.kind(statement) else {
                return None;
            };
            let mut node = statement.argument?;

            loop {
                node = match ast.kind(node) {
                    NodeKind::Unary(unary) if unary.operator == UnaryOp::New => return Some(node),
                    NodeKind::Call(call) => call.base,
                    NodeKind::Member(member) => member.base,
                    NodeKind::Parenthesis(parenthesis) => parenthesis.expression,
                    _ => return None,
                };
            }
        })
    }

    pub(crate) fn class_type(&mut self, id: TypeNameId) -> Option<TypeId> {
        let maps = self.declarations.class_maps.get(&id)?.clone();
        let objects: Vec<TypeId> = maps.into_iter().map(|map| self.object_type(map)).collect();

        Some(self.types.union_all(objects))
    }

    /// Returns `None` until inference reaches the declaration.
    pub(crate) fn resolve_declaration_type(
        &mut self,
        id: TypeNameId,
        arguments: Vec<TypeId>,
    ) -> Option<TypeId> {
        let declaration = self.model.type_scope().get(id);

        match declaration.kind {
            TypeNameKind::Alias => Some(self.alias_type(id, &arguments)),
            TypeNameKind::Custom => {
                let map = declaration.map?;

                Some(self.custom_type(map, arguments))
            }
            TypeNameKind::Enum => self.declarations.enum_types.get(&id).copied(),
            TypeNameKind::Class => self.class_type(id),
        }
    }

    pub(super) fn finish_type_names(&mut self) {
        let ids: Vec<(TypeNameId, TypeNameKind)> = self
            .model
            .type_scope()
            .iter()
            .map(|(id, declaration)| (id, declaration.kind))
            .collect();

        for (id, kind) in ids {
            if kind == TypeNameKind::Custom {
                continue;
            }

            let ty = self.resolve_declaration_type(id, Vec::new());

            self.model.type_scope_mut().get_mut(id).ty = ty;
        }
    }

    /// Reports import collisions at uses; reports include and own collisions at declarations.
    pub(super) fn validate_type_names(&mut self) {
        let scope = self.model.type_scope();
        let mut pairs: FxHashSet<(TypeNameId, TypeNameId)> = FxHashSet::default();
        let mut api_names: FxHashSet<TypeNameId> = FxHashSet::default();
        let mut import_collisions: Vec<(DocumentIndex, Vec<TypeNameId>)> = Vec::new();

        for (name, ids) in scope.names() {
            let is_api_type = self.is_api_type_name(name);

            if ids.len() < 2 && !is_api_type {
                continue;
            }

            for viewer in 0..self.program.documents.len() {
                let viewer =
                    DocumentIndex::try_from(viewer).expect("value fits the target integer type");
                let visible: Vec<TypeNameId> = ids
                    .iter()
                    .copied()
                    .filter(|&id| scope.is_visible(viewer, scope.get(id).document))
                    .collect();

                if is_api_type {
                    api_names.extend(&visible);
                }

                let (include_ids, import_ids): (Vec<TypeNameId>, Vec<TypeNameId>) =
                    visible.into_iter().partition(|&id| {
                        scope.reach(viewer, scope.get(id).document) == Some(TypeReach::Include)
                    });

                for (index, &first) in include_ids.iter().enumerate() {
                    for &second in &include_ids[index + 1..] {
                        pairs.insert((first, second));
                    }
                }

                if include_ids.is_empty() && import_ids.len() > 1 {
                    import_collisions.push((viewer, import_ids));
                }
            }
        }

        let mut reports: Vec<(DocumentIndex, Span, String)> = Vec::new();

        import_collisions.sort_unstable();

        for (viewer, ids) in import_collisions {
            let name = &scope.get(ids[0]).name;
            let meanings: Vec<String> = ids
                .iter()
                .map(|&id| scope.qualified_name(viewer, id))
                .collect();
            let message = format!("\"{name}\" can mean {}.", format_list(&meanings, "or"));

            for span in type_name_uses(self.program.ast(viewer), name) {
                reports.push((viewer, span, message.clone()));
            }
        }

        let mut pairs: Vec<(TypeNameId, TypeNameId)> = pairs.into_iter().collect();
        let mut api_names: Vec<TypeNameId> = api_names.into_iter().collect();

        pairs.sort_unstable();
        api_names.sort_unstable();

        for (first, second) in pairs {
            for (at, other) in [(first, second), (second, first)] {
                let (at, other) = (scope.get(at), scope.get(other));

                reports.push((
                    at.document,
                    at.span,
                    format!(
                        "\"{}\" is also declared at {}.",
                        at.name,
                        self.describe_place(other.document, other.span)
                    ),
                ));
            }
        }

        for id in api_names {
            let declaration = scope.get(id);

            reports.push((
                declaration.document,
                declaration.span,
                format!("\"{}\" is the name of an API type.", declaration.name),
            ));
        }

        for (document, span, message) in reports {
            self.report_span(
                document,
                DiagnosticKind::DuplicateDeclaration,
                span,
                message,
            );
        }
    }

    fn describe_place(&self, document: DocumentIndex, span: Span) -> String {
        let source = self.program.document(document);
        let line = source.ast.lines().line(span.start);

        format!("{}:{line}", source.uri.label())
    }

    fn is_api_type_name(&self, name: &str) -> bool {
        Self::is_builtin_type_name(name)
            || !matches!(
                self.program.api.lookup_type(name),
                meta_utils::TypeLookup::Unknown
            )
    }

    pub(crate) fn is_builtin_type_name(name: &str) -> bool {
        use greybel_symbols::annotations::{ANY, BOOL, BOOLEAN, NEVER, NIL, UNKNOWN};
        use greybel_symbols::names::SELF;
        use greybel_symbols::types;

        [
            types::NUMBER,
            types::STRING,
            types::NULL,
            types::LIST,
            types::MAP,
            types::FUNCTION,
            types::FUNC_REF,
            BOOL,
            BOOLEAN,
            NIL,
            ANY,
            NEVER,
            UNKNOWN,
            SELF,
        ]
        .contains(&name)
    }
}

/// `a`, `a or b`, `a, b or c`.
pub(super) fn format_list(items: &[String], conjunction: &str) -> String {
    match items {
        [] => String::new(),
        [item] => item.clone(),
        [head @ .., last] => format!("{} {conjunction} {last}", head.join(", ")),
    }
}
