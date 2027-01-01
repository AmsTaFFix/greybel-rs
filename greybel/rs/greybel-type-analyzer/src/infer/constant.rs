use std::borrow::Cow;

use greybel_core::{BinaryOp, LiteralValue, NodeId, NodeKind};
use greybel_symbols::names::{GLOBALS, LOCALS, OUTER};
use rustc_hash::{FxHashMap, FxHashSet};

use super::Inference;
use crate::layer::{LayeredMap, LayeredSet};
use crate::model::{DocumentIndex, KeyRef, NameId, ScopeId, Site};

type ConstantVariable = (ScopeId, NameId);

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ConstantKey<'a> {
    String(Cow<'a, str>),
    Number(KeyRef<'static>),
}

impl<'a> ConstantKey<'a> {
    pub(crate) fn as_key_ref(&self) -> KeyRef<'_> {
        match self {
            Self::String(text) => KeyRef::String(text),
            Self::Number(key) => *key,
        }
    }

    fn concat(left: Self, right: Self) -> Option<Self> {
        match (left, right) {
            (Self::String(mut left), Self::String(right)) => {
                left.to_mut().push_str(&right);

                Some(Self::String(left))
            }
            (Self::String(mut left), Self::Number(right)) => {
                left.to_mut()
                    .push_str(&Self::integer_text(Self::key_number(right))?);

                Some(Self::String(left))
            }
            (Self::Number(left), Self::String(right)) => Some(Self::String(Cow::Owned(format!(
                "{}{}",
                Self::integer_text(Self::key_number(left))?,
                right
            )))),
            (Self::Number(left), Self::Number(right)) => Some(Self::Number(KeyRef::from_number(
                Self::key_number(left) + Self::key_number(right),
            ))),
        }
    }

    fn key_number(key: KeyRef<'static>) -> f64 {
        match key {
            KeyRef::Number(bits) => f64::from_bits(bits),
            KeyRef::String(_) => unreachable!("number keys contain numeric bits"),
        }
    }

    fn integer_text(value: f64) -> Option<String> {
        if !value.is_finite() || value.fract() != 0.0 {
            return None;
        }

        if value.abs() < 1e15 {
            #[expect(clippy::cast_possible_truncation, reason = "the value is an integer")]
            return Some((value as i64).to_string());
        }

        Some(format!("{value:.0}"))
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ConstantTable {
    writes: ConstantWriteTable,
    dynamic_scopes: LayeredSet<ScopeId>,
}

type ConstantWriteTable = LayeredMap<ConstantVariable, ConstantWrite>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ConstantWrite {
    count: usize,
    source: Option<ConstantSource>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConstantSource {
    Value(Site),
    Element(Site),
}

#[derive(Debug, Clone, Copy)]
struct AliasSource {
    variable: ConstantVariable,
    init: Site,
    scope: ScopeId,
}

#[derive(Debug, Clone, Copy)]
enum ScopeKey {
    Name(NameId),
    Expression(Site),
}

#[derive(Debug, Clone, Copy)]
struct ScopeWrite {
    base: Site,
    scope: ScopeId,
    key: ScopeKey,
    init: Option<Site>,
}

type ConstantSourceTable = (ConstantWriteTable, Vec<AliasSource>, Vec<ScopeWrite>);

impl<'a> Inference<'a> {
    pub(super) fn declare_constants(&mut self, documents: FxHashSet<DocumentIndex>) {
        let (writes, aliases, scope_writes) = self.collect_constant_sources(documents);

        self.resolve_constants(&writes, &aliases, &scope_writes);
        self.position.document = self.program.root;
    }

    fn collect_constant_sources(
        &mut self,
        documents: FxHashSet<DocumentIndex>,
    ) -> ConstantSourceTable {
        let mut direct_writes = ConstantWriteTable::default();
        let mut alias_sources = Vec::new();
        let mut scope_writes = Vec::new();
        let mut parameters = FxHashSet::default();

        for document in documents {
            self.position.document = document;

            let ast = self.ast();
            let nodes: Vec<_> = ast.descendants(ast.root()).collect();

            for &node in &nodes {
                let NodeKind::Function(function) = ast.kind(node) else {
                    continue;
                };
                let scope = ScopeId::Function(
                    self.model
                        .function_at(self.position.site(node))
                        .expect("declared function scope"),
                );

                for &parameter in ast.list(function.parameters) {
                    let variable = match ast.kind(parameter) {
                        NodeKind::Assignment(assignment) => {
                            parameters.insert(self.position.site(parameter));

                            assignment.variable
                        }
                        _ => parameter,
                    };
                    let Some(name) = self.identifier_name_id(variable) else {
                        continue;
                    };

                    ConstantTable::add_write(&mut direct_writes, (scope, name), None);
                }
            }

            for node in nodes {
                let scope = self.constant_scope(self.position.site(node));

                match ast.kind(node) {
                    NodeKind::Assignment(assignment)
                        if !parameters.contains(&self.position.site(node)) =>
                    {
                        let init = (!assignment.shorthand).then_some(assignment.init);

                        if let Some(name) = self.identifier_name_id(assignment.variable) {
                            let variable = (scope, name);

                            ConstantTable::add_write(
                                &mut direct_writes,
                                variable,
                                init.map(|node| ConstantSource::Value(self.position.site(node))),
                            );
                            alias_sources.push(AliasSource {
                                variable,
                                init: self.position.site(assignment.init),
                                scope,
                            });
                        } else {
                            self.collect_scope_write(
                                assignment.variable,
                                scope,
                                init.map(|node| self.position.site(node)),
                                &mut scope_writes,
                            );
                        }
                    }
                    NodeKind::For(for_loop) => {
                        if let Some(name) = self.identifier_name_id(for_loop.variable) {
                            ConstantTable::add_write(
                                &mut direct_writes,
                                (scope, name),
                                Some(ConstantSource::Element(
                                    self.position.site(for_loop.sequence),
                                )),
                            );
                        }
                    }
                    _ => {}
                }
            }
        }

        (direct_writes, alias_sources, scope_writes)
    }

    fn resolve_constants(
        &mut self,
        direct_writes: &ConstantWriteTable,
        alias_sources: &[AliasSource],
        scope_writes: &[ScopeWrite],
    ) {
        let mut aliases = FxHashMap::default();
        let mut writes = direct_writes.clone();
        let mut dynamic_scopes = LayeredSet::default();
        let limit = alias_sources.len() + scope_writes.len() + 2;
        let mut is_stable = false;

        for _ in 0..limit {
            let mut next_aliases = aliases.clone();
            let mut next_writes = direct_writes.clone();
            let mut next_dynamic_scopes = LayeredSet::default();

            for source in alias_sources {
                let scopes = self.constant_scopes(
                    source.init,
                    source.scope,
                    &aliases,
                    &mut FxHashSet::default(),
                );

                next_aliases
                    .entry(source.variable)
                    .or_default()
                    .extend(scopes);
            }

            for write in scope_writes {
                let scopes = self.constant_scopes(
                    write.base,
                    write.scope,
                    &aliases,
                    &mut FxHashSet::default(),
                );

                for scope in scopes {
                    let names = match write.key {
                        ScopeKey::Name(name) => vec![name],
                        ScopeKey::Expression(site) => {
                            let Some(keys) = self.constant_keys_at(
                                site,
                                write.scope,
                                &writes,
                                &dynamic_scopes,
                                &mut FxHashSet::default(),
                            ) else {
                                next_dynamic_scopes.insert(scope);

                                continue;
                            };

                            keys.iter()
                                .filter_map(|key| match key {
                                    ConstantKey::String(text) => Some(self.model.insert_name(text)),
                                    ConstantKey::Number(_) => None,
                                })
                                .collect()
                        }
                    };

                    for name in names {
                        let variable = (scope, name);

                        ConstantTable::add_write(
                            &mut next_writes,
                            variable,
                            write.init.map(ConstantSource::Value),
                        );
                        if let Some(init) = write.init {
                            let values = self.constant_scopes(
                                init,
                                write.scope,
                                &aliases,
                                &mut FxHashSet::default(),
                            );

                            next_aliases.entry(variable).or_default().extend(values);
                        }
                    }
                }
            }

            if next_aliases == aliases
                && next_writes == writes
                && next_dynamic_scopes == dynamic_scopes
            {
                is_stable = true;
                break;
            }

            aliases = next_aliases;
            writes = next_writes;
            dynamic_scopes = next_dynamic_scopes;
        }

        if !is_stable {
            dynamic_scopes = LayeredSet::default();
            dynamic_scopes.insert(ScopeId::Global);

            for function in self.model.functions() {
                dynamic_scopes.insert(ScopeId::Function(function));
            }
        }

        let constants = &mut self.declarations.constants;

        for (&variable, &write) in writes.iter() {
            constants.writes.insert(variable, write);
        }

        for &scope in dynamic_scopes.iter() {
            constants.dynamic_scopes.insert(scope);
        }
    }

    fn collect_scope_write(
        &self,
        target: NodeId,
        scope: ScopeId,
        init: Option<Site>,
        writes: &mut Vec<ScopeWrite>,
    ) {
        let (base, key) = match self.ast().kind(target) {
            NodeKind::Member(member) => {
                let Some(name) = self.identifier_name_id(member.identifier) else {
                    return;
                };

                (member.base, ScopeKey::Name(name))
            }
            NodeKind::Index(index) => (
                index.base,
                ScopeKey::Expression(self.position.site(index.index)),
            ),
            NodeKind::Parenthesis(parenthesis) => {
                return self.collect_scope_write(parenthesis.expression, scope, init, writes);
            }
            _ => return,
        };

        writes.push(ScopeWrite {
            base: self.position.site(base),
            scope,
            key,
            init,
        });
    }

    /// Constants use declaration-site scopes, not call-context copies.
    fn declared_scope(&self, scope: ScopeId) -> ScopeId {
        let ScopeId::Function(function) = scope else {
            return scope;
        };
        let data = self.model.function(function);

        if data.context.is_none() {
            return scope;
        }

        self.model
            .function_at(data.site)
            .map_or(scope, ScopeId::Function)
    }

    fn constant_scope(&self, site: Site) -> ScopeId {
        let ast = self.program.ast(site.document);

        match ast.node(site.node).scope {
            Some(scope) if scope != ast.root() => ScopeId::Function(
                self.model
                    .function_at(Site {
                        document: site.document,
                        node: scope,
                    })
                    .expect("declared function scope"),
            ),
            _ => self.program.top_level_scope(site.document),
        }
    }

    fn constant_scopes(
        &self,
        site: Site,
        scope: ScopeId,
        aliases: &FxHashMap<ConstantVariable, FxHashSet<ScopeId>>,
        stack: &mut FxHashSet<ConstantVariable>,
    ) -> FxHashSet<ScopeId> {
        let ast = self.program.ast(site.document);

        match ast.kind(site.node) {
            NodeKind::Parenthesis(parenthesis) => self.constant_scopes(
                Site {
                    document: site.document,
                    node: parenthesis.expression,
                },
                scope,
                aliases,
                stack,
            ),
            NodeKind::Ternary(ternary) => {
                let mut scopes = self.constant_scopes(
                    Site {
                        document: site.document,
                        node: ternary.then_branch,
                    },
                    scope,
                    aliases,
                    stack,
                );

                scopes.extend(self.constant_scopes(
                    Site {
                        document: site.document,
                        node: ternary.else_branch,
                    },
                    scope,
                    aliases,
                    stack,
                ));

                scopes
            }
            NodeKind::Identifier(identifier) => {
                let name = ast.resolve(identifier.name);

                match name {
                    GLOBALS => return FxHashSet::from_iter([ScopeId::Global]),
                    LOCALS => return FxHashSet::from_iter([scope]),
                    OUTER => return FxHashSet::from_iter([self.model.outer_scope(scope)]),
                    _ => {}
                }

                let name = self.program.atom_name(site.document, identifier.name);
                let Some(variable) = self
                    .model
                    .visible_scopes(scope)
                    .map(|scope| (scope, name))
                    .find(|variable| {
                        self.model.variable_by_id(variable.0, name).is_some()
                            || aliases.contains_key(variable)
                    })
                else {
                    return FxHashSet::default();
                };

                if !stack.insert(variable) {
                    return FxHashSet::default();
                }

                let scopes = aliases.get(&variable).cloned().unwrap_or_default();

                stack.remove(&variable);

                scopes
            }
            _ => FxHashSet::default(),
        }
    }

    pub(crate) fn constant_key(&self, node: NodeId) -> Option<ConstantKey<'a>> {
        let mut keys = self.constant_keys(node)?;

        (keys.len() == 1).then(|| keys.remove(0))
    }

    pub(crate) fn constant_keys(&self, node: NodeId) -> Option<Vec<ConstantKey<'a>>> {
        self.constant_keys_at(
            self.position.site(node),
            self.declared_scope(self.position.scope),
            &self.declarations.constants.writes,
            &self.declarations.constants.dynamic_scopes,
            &mut FxHashSet::default(),
        )
    }

    fn constant_keys_at(
        &self,
        site: Site,
        scope: ScopeId,
        writes: &ConstantWriteTable,
        dynamic_scopes: &LayeredSet<ScopeId>,
        stack: &mut FxHashSet<ConstantVariable>,
    ) -> Option<Vec<ConstantKey<'a>>> {
        let ast = self.program.ast(site.document);
        let child = |node| Site {
            document: site.document,
            node,
        };

        match ast.kind(site.node) {
            NodeKind::Literal(literal) => match &literal.value {
                LiteralValue::String(text) => Some(vec![ConstantKey::String(ast.read(*text))]),
                LiteralValue::Number(number) => {
                    let number = if literal.has_negation {
                        -number
                    } else {
                        *number
                    };

                    Some(vec![ConstantKey::Number(KeyRef::from_number(number))])
                }
                _ => None,
            },
            NodeKind::Parenthesis(parenthesis) => self.constant_keys_at(
                child(parenthesis.expression),
                scope,
                writes,
                dynamic_scopes,
                stack,
            ),
            NodeKind::Identifier(identifier) => {
                let name = self.program.atom_name(site.document, identifier.name);
                let variable = self
                    .model
                    .visible_scopes(scope)
                    .map(|scope| (scope, name))
                    .find(|variable| {
                        self.model.variable_by_id(variable.0, name).is_some()
                            || writes.contains_key(variable)
                    })?;
                let variable_scope = variable.0;
                let write = writes.get(&variable)?;

                if write.count != 1
                    || dynamic_scopes.contains(&variable_scope)
                    || !stack.insert(variable)
                {
                    return None;
                }

                let keys = match write.source? {
                    ConstantSource::Value(init) => self.constant_keys_at(
                        init,
                        self.constant_scope(init),
                        writes,
                        dynamic_scopes,
                        stack,
                    ),
                    ConstantSource::Element(sequence) => {
                        self.collect_element_keys(sequence, writes, dynamic_scopes, stack)
                    }
                };

                stack.remove(&variable);

                keys
            }
            NodeKind::Binary(binary) if binary.operator == BinaryOp::Add => {
                let left = self.constant_keys_at(
                    child(binary.left),
                    scope,
                    writes,
                    dynamic_scopes,
                    stack,
                )?;
                let right = self.constant_keys_at(
                    child(binary.right),
                    scope,
                    writes,
                    dynamic_scopes,
                    stack,
                )?;

                if left.len() * right.len() > ConstantTable::KEY_LIMIT {
                    return None;
                }

                let mut keys = Vec::new();

                for left in &left {
                    for right in &right {
                        ConstantTable::add_key(
                            &mut keys,
                            ConstantKey::concat(left.clone(), right.clone())?,
                        );
                    }
                }

                Some(keys)
            }
            _ => None,
        }
    }

    fn collect_element_keys(
        &self,
        sequence: Site,
        writes: &ConstantWriteTable,
        dynamic_scopes: &LayeredSet<ScopeId>,
        stack: &mut FxHashSet<ConstantVariable>,
    ) -> Option<Vec<ConstantKey<'a>>> {
        let ast = self.program.ast(sequence.document);
        let NodeKind::List(list) = ast.kind(sequence.node) else {
            return None;
        };
        let scope = self.constant_scope(sequence);
        let mut keys = Vec::new();

        for &item in ast.list(list.items) {
            let NodeKind::ListItem(item) = ast.kind(item) else {
                return None;
            };
            let site = Site {
                document: sequence.document,
                node: item.value,
            };

            for key in self.constant_keys_at(site, scope, writes, dynamic_scopes, stack)? {
                ConstantTable::add_key(&mut keys, key);
            }

            if keys.len() > ConstantTable::KEY_LIMIT {
                return None;
            }
        }

        Some(keys)
    }
}

impl ConstantTable {
    const KEY_LIMIT: usize = 256;

    pub(crate) fn share(&mut self) {
        self.writes.share();
        self.dynamic_scopes.share();
    }

    fn add_write(
        writes: &mut ConstantWriteTable,
        variable: ConstantVariable,
        source: Option<ConstantSource>,
    ) {
        let write = writes.get_or_default(variable);

        write.count += 1;
        if write.count == 1 {
            write.source = source;
        }
    }

    fn add_key<'a>(keys: &mut Vec<ConstantKey<'a>>, key: ConstantKey<'a>) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
}
