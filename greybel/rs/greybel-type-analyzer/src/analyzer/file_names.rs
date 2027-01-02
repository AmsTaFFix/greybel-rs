use greybel_core::syntax::Call;
use greybel_core::{Ast, LiteralValue, NodeId, NodeKind, UnaryOp};
use rustc_hash::{FxHashMap, FxHashSet};

/// The name of a variable or of the member that `node` reads or sets.
pub(crate) fn accessed_name(ast: &Ast, node: NodeId) -> Option<&str> {
    match ast.kind(node) {
        NodeKind::Index(index) => string_value(ast, index.index),
        _ => ast.name(node),
    }
}

pub(crate) fn string_value(ast: &Ast, node: NodeId) -> Option<&str> {
    match ast.kind(node) {
        NodeKind::Literal(literal) => match literal.value {
            LiteralValue::String(text) => Some(ast.slice(text.span())),
            _ => None,
        },
        _ => None,
    }
}

/// The list or map that `call` adds its arguments to.
pub(crate) fn extended_receiver(ast: &Ast, call: &Call) -> Option<NodeId> {
    if !matches!(accessed_name(ast, call.base)?, "push" | "insert") {
        return None;
    }

    match ast.kind(call.base) {
        NodeKind::Member(member) => Some(member.base),
        _ => ast.list(call.arguments).first().copied(),
    }
}

/// The names that a receiver gets its type through.
#[derive(Debug, Default)]
pub(crate) struct TypeSources {
    /// Variables and members.
    pub(crate) assigned: FxHashSet<String>,
    /// Functions with a parameter that the type comes from.
    pub(crate) called: FxHashSet<String>,
    /// Variables, members and functions with a value of the searched type.
    pub(crate) owners: FxHashSet<String>,
}

/// Where a name or an argument can get its value.
#[derive(Debug, Default)]
struct ValueNames<'w> {
    names: FxHashSet<&'w str>,
    /// It is given in a call that the names don't show, as that of a function passed with `@`.
    is_open: bool,
}

/// How values reach the names of a file. Names stand for all variables and members that have them.
#[derive(Debug, Default)]
pub(super) struct FileNames<'w> {
    all: FxHashSet<&'w str>,
    assigned: FxHashSet<&'w str>,
    values: FxHashMap<&'w str, ValueNames<'w>>,
    arguments: FxHashMap<&'w str, ValueNames<'w>>,
    /// The functions that have a parameter of the name.
    parameter_functions: FxHashMap<&'w str, FxHashSet<&'w str>>,
}

impl<'w> FileNames<'w> {
    pub(super) fn new(ast: &'w Ast) -> Self {
        let mut names = Self::default();

        for (node, data) in ast.nodes().iter() {
            match &data.kind {
                NodeKind::Assignment(assignment) => {
                    names
                        .assigned
                        .extend(accessed_name(ast, assignment.variable));
                    names.add_values(ast, assignment.variable, assignment.init);
                }
                NodeKind::MapEntry(entry) => {
                    names.assigned.extend(string_value(ast, entry.key));
                    names.add_values(ast, entry.key, entry.value);
                }
                NodeKind::For(for_loop) => {
                    names.add_values(ast, for_loop.variable, for_loop.sequence);
                }
                NodeKind::Call(call) => {
                    let arguments = ast.list(call.arguments);

                    if let Some(function) = accessed_name(ast, call.base) {
                        let values = &mut names.arguments.entry(function).or_default().names;

                        for &argument in arguments {
                            Self::collect_value_names(ast, argument, values);
                        }
                    }

                    if let Some(receiver) = extended_receiver(ast, call) {
                        for &argument in arguments.iter().filter(|&&it| it != receiver) {
                            names.add_values(ast, receiver, argument);
                        }
                    }
                }
                NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => {
                    if let Some(function) = accessed_name(ast, unary.argument) {
                        names.arguments.entry(function).or_default().is_open = true;
                    }
                }
                NodeKind::Function(function) => {
                    let name = function.assignment.and_then(|node| match ast.kind(node) {
                        NodeKind::Assignment(assignment) => accessed_name(ast, assignment.variable),
                        _ => None,
                    });

                    for &parameter in ast.list(function.parameters) {
                        let parameter = match ast.kind(parameter) {
                            NodeKind::Assignment(assignment) => ast.name(assignment.variable),
                            _ => ast.name(parameter),
                        };
                        let Some(parameter) = parameter else {
                            continue;
                        };

                        match name {
                            Some(name) => {
                                names
                                    .parameter_functions
                                    .entry(parameter)
                                    .or_default()
                                    .insert(name);
                            }
                            None => names.values.entry(parameter).or_default().is_open = true,
                        }
                    }
                }
                NodeKind::Identifier(_) | NodeKind::Literal(_) => {
                    names
                        .all
                        .extend(ast.name(node).or_else(|| string_value(ast, node)));
                }
                _ => {}
            }
        }

        names
    }

    /// Adds the names of `value` to each name in `target`: a member that is set also belongs to the map it is set on.
    fn add_values(&mut self, ast: &'w Ast, target: NodeId, value: NodeId) {
        let mut targets = FxHashSet::default();
        let mut values = FxHashSet::default();

        Self::collect_value_names(ast, target, &mut targets);
        Self::collect_value_names(ast, value, &mut values);

        for target in targets {
            self.values.entry(target).or_default().names.extend(&values);
        }
    }

    /// The names in an expression. Of a function in it, those of the values that it returns.
    fn collect_value_names(ast: &'w Ast, node: NodeId, names: &mut FxHashSet<&'w str>) {
        let mut nodes = ast.descendants(node);

        while let Some(node) = nodes.next() {
            if !matches!(ast.kind(node), NodeKind::Function(_)) {
                names.extend(ast.name(node).or_else(|| string_value(ast, node)));

                continue;
            }

            nodes.skip_children();

            for node in ast.descendants(node) {
                if let NodeKind::Return(statement) = ast.kind(node)
                    && let Some(argument) = statement.argument
                {
                    Self::collect_value_names(ast, argument, names);
                }
            }
        }
    }

    /// Whether a value of one of the owners can reach one of the sources through the names of `files`.
    pub(super) fn can_reach(files: &[&Self], sources: &TypeSources) -> bool {
        let is_owner = |names: &FxHashSet<&str>| {
            sources
                .owners
                .iter()
                .any(|name| names.contains(name.as_str()))
        };

        if !files.iter().any(|file| is_owner(&file.all)) {
            return false;
        }

        let assigned = sources.assigned.iter().map(String::as_str);
        let called = sources.called.iter().map(String::as_str);
        let mut functions: Vec<&str> = called.collect();
        let mut names: Vec<&str> = assigned
            .filter(|name| files.iter().any(|file| file.assigned.contains(name)))
            .collect();
        let mut visited_functions: FxHashSet<&str> = functions.iter().copied().collect();
        let mut visited_names: FxHashSet<&str> = names.iter().copied().collect();

        loop {
            let values: Vec<&ValueNames<'w>> = if let Some(function) = functions.pop() {
                files
                    .iter()
                    .filter_map(|file| file.arguments.get(function))
                    .collect()
            } else if let Some(name) = names.pop() {
                for file in files {
                    for &function in file.parameter_functions.get(name).into_iter().flatten() {
                        if visited_functions.insert(function) {
                            functions.push(function);
                        }
                    }
                }

                files
                    .iter()
                    .filter_map(|file| file.values.get(name))
                    .collect()
            } else {
                return false;
            };

            for value in values {
                if value.is_open || is_owner(&value.names) {
                    return true;
                }

                for &name in &value.names {
                    if visited_names.insert(name) {
                        names.push(name);
                    }
                }
            }
        }
    }
}
