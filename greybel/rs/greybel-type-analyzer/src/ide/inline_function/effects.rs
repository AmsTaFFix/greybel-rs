use greybel_core::{NodeId, NodeKind, UnaryOp};

use super::FunctionUse;
use super::wrapper::{Parameter, Wrapper};
use crate::analysis::Analysis;
use crate::ide::module_edit::{ImportingFile, Result, is_variable};
use crate::types::{FunctionRef, Type};

/// Functions of the game that change nothing and whose result depends only on their arguments.
const PURE_FUNCTIONS: [&str; 27] = [
    "abs",
    "ceil",
    "char",
    "code",
    "floor",
    "hasIndex",
    "has_index",
    "indexOf",
    "indexes",
    "is_match",
    "join",
    "lastIndexOf",
    "len",
    "lower",
    "max",
    "min",
    "round",
    "sign",
    "split",
    "sqrt",
    "str",
    "to_int",
    "trim",
    "typeof",
    "upper",
    "val",
    "values",
];

/// What the evaluation of an expression does, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Parameter {
        index: usize,
        is_conditional: bool,
        /// Whether `@` keeps the value from being called.
        is_raw: bool,
    },
    /// Reads a local variable, which no other function changes.
    Local,
    /// Reads what a function can change.
    Read,
    /// Calls a function that can change something, or may do so.
    Effect,
}

/// Reads in which order the expressions of a file are evaluated.
pub struct Evaluation<'w> {
    file: ImportingFile<'w>,
    types: Option<&'w Analysis>,
}

impl<'w> Evaluation<'w> {
    /// Without `types` names and calls count as harmless if they can be.
    pub fn new(file: ImportingFile<'w>, types: Option<&'w Analysis>) -> Self {
        Self { file, types }
    }

    pub fn events(&self, node: NodeId, parameters: &[Parameter<'w>]) -> Vec<Event> {
        let mut events = Vec::new();

        self.add_events(node, parameters, false, &mut events);

        events
    }

    fn add_events(
        &self,
        node: NodeId,
        parameters: &[Parameter<'w>],
        is_conditional: bool,
        events: &mut Vec<Event>,
    ) {
        let ast = self.file.ast;
        let parameter_of = |node: NodeId| {
            let name = ast.name(node).filter(|_| is_variable(ast, node))?;

            parameters
                .iter()
                .position(|parameter| parameter.name == name)
        };
        let mut add = |node: NodeId, is_conditional: bool| {
            self.add_events(node, parameters, is_conditional, events);
        };

        match ast.kind(node) {
            NodeKind::Literal(_) | NodeKind::Function(_) => {}
            NodeKind::Identifier(_) => match parameter_of(node) {
                Some(index) => events.push(Event::Parameter {
                    index,
                    is_conditional,
                    is_raw: false,
                }),
                None if self.is_module(node) => {}
                None => events.push(self.read_event(node, Event::Local)),
            },
            NodeKind::Member(member) => {
                add(member.base, is_conditional);
                events.push(self.read_event(node, Event::Read));
            }
            NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => {
                match ast.kind(unary.argument) {
                    NodeKind::Identifier(_) => match parameter_of(unary.argument) {
                        Some(index) => events.push(Event::Parameter {
                            index,
                            is_conditional,
                            is_raw: true,
                        }),
                        None => events.push(Event::Local),
                    },
                    NodeKind::Member(member) => {
                        add(member.base, is_conditional);
                        events.push(Event::Read);
                    }
                    _ => add(unary.argument, is_conditional),
                }
            }
            NodeKind::Index(index) => {
                add(index.base, is_conditional);
                add(index.index, is_conditional || index.optional);
                events.push(Event::Read);
            }
            NodeKind::Call(call) => {
                let has_optional_part = match ast.kind(call.base) {
                    NodeKind::Member(member) => {
                        add(member.base, is_conditional);

                        member.optional
                    }
                    NodeKind::Index(index) => {
                        add(index.base, is_conditional);
                        add(index.index, is_conditional);

                        index.optional
                    }
                    _ => false,
                };

                for &argument in ast.list(call.arguments) {
                    add(
                        argument,
                        is_conditional || call.optional || has_optional_part,
                    );
                }

                events.push(self.call_event(call.base));
            }
            NodeKind::Logical(logical) => {
                add(logical.left, is_conditional);
                add(logical.right, true);
            }
            NodeKind::Ternary(ternary) => {
                add(ternary.condition, is_conditional);
                add(ternary.then_branch, true);
                add(ternary.else_branch, true);
            }
            NodeKind::Coalesce(coalesce) => {
                add(coalesce.left, is_conditional);
                add(coalesce.right, true);
            }
            _ => {
                for child in ast.children(node) {
                    add(child, is_conditional);
                }
            }
        }
    }

    fn is_module(&self, node: NodeId) -> bool {
        self.file
            .ast
            .name(node)
            .is_some_and(|name| self.file.binding_named(name).is_some())
    }

    /// `harmless`, unless the name of the value can be one of a function, which a read calls.
    fn read_event(&self, node: NodeId, harmless: Event) -> Event {
        let Some(analysis) = self.types else {
            return harmless;
        };
        let types = analysis.types();
        let is_harmless = self.type_variants(node).is_some_and(|variants| {
            variants.iter().all(|ty| match types.get(*ty) {
                Type::Unknown | Type::Any => false,
                Type::Function(function) => Self::is_pure(analysis, *function),
                _ => true,
            })
        });

        if is_harmless { harmless } else { Event::Effect }
    }

    fn call_event(&self, callee: NodeId) -> Event {
        let ast = self.file.ast;
        let name = match ast.kind(callee) {
            NodeKind::Member(member) => ast.text(member.identifier),
            _ => ast.name(callee),
        };

        if !name.is_some_and(|name| PURE_FUNCTIONS.contains(&name)) {
            return Event::Effect;
        }

        let Some(analysis) = self.types else {
            return Event::Read;
        };
        let is_pure = self.type_variants(callee).is_some_and(|variants| {
            variants.iter().all(|ty| {
                matches!(analysis.types().get(*ty), Type::Function(function)
                    if Self::is_pure(analysis, *function))
            })
        });

        if is_pure { Event::Read } else { Event::Effect }
    }

    fn type_variants(&self, node: NodeId) -> Option<Vec<crate::types::TypeId>> {
        let analysis = self.types?;
        let ty = analysis.node_type(analysis.document(self.file.file)?, node)?;

        Some(analysis.types().variants(ty).collect())
    }

    fn is_pure(analysis: &Analysis, function: FunctionRef) -> bool {
        let name = match function {
            FunctionRef::Api(function) => function.name,
            FunctionRef::ApiMethod(id) => analysis.model().api_method(id).function.name,
            _ => return false,
        };

        PURE_FUNCTIONS.contains(&name)
    }

    /// Refuses a call in this file whose arguments the expression with the events `body` would evaluate another number
    /// of times or in another order than the call.
    pub fn check_arguments(
        &self,
        body: &[Event],
        wrapper: &Wrapper<'w>,
        function_use: &FunctionUse,
    ) -> Result<()> {
        let ast = self.file.ast;
        let is_function_code = ast.nodes().iter().any(|(node, data)| {
            matches!(data.kind, NodeKind::Function(_))
                && super::contains_use(ast, node, ast.span(function_use.node))
        });
        let places = |index: usize| {
            body.iter()
                .enumerate()
                .filter_map(move |(place, event)| match *event {
                    Event::Parameter {
                        index: other,
                        is_conditional,
                        is_raw,
                    } if other == index => Some((place, is_conditional, is_raw)),
                    _ => None,
                })
        };
        let mut earlier_arguments: Vec<(usize, ArgumentKind)> = Vec::new();

        for (index, &argument) in function_use.arguments.iter().enumerate() {
            let name = wrapper.parameters[index].name;
            let refuse = |reason: String| Err(self.file.refusal(ast.span(argument), reason));
            let events = self.events(argument, &[]);
            let kind = ArgumentKind::new(&events, is_function_code);
            let count = places(index).count();

            if count == 0 && kind.has_effect {
                return refuse(format!(
                    "the function leaves `{name}` unused, and this argument can have an effect"
                ));
            }

            if count > 1 && (kind.has_effect || !self.is_repeatable(argument)) {
                return refuse(format!(
                    "the function uses `{name}` {count} times, and this argument isn't a plain value"
                ));
            }

            let is_function = self.is_function(argument);

            for (place, is_conditional, is_raw) in places(index) {
                if is_function && !is_raw {
                    return refuse(format!(
                        "the function calls `{name}`, which gets a function"
                    ));
                }

                if kind.has_effect && is_conditional {
                    return refuse(format!(
                        "the function uses `{name}` under a condition, and this argument can have an effect"
                    ));
                }

                let is_reordered = body[..place].iter().any(|event| match event {
                    Event::Effect => kind.has_effect || kind.reads_state,
                    Event::Read => kind.has_effect,
                    Event::Local | Event::Parameter { .. } => false,
                });

                if is_reordered {
                    return refuse(format!(
                        "the function does something else before it uses `{name}`, and this argument can depend on that"
                    ));
                }
            }

            for &(earlier, earlier_kind) in &earlier_arguments {
                let depends = kind.has_effect && earlier_kind.is_variable()
                    || earlier_kind.has_effect && kind.is_variable();
                let is_swapped = places(earlier)
                    .any(|(before, ..)| places(index).any(|(after, ..)| after < before));

                if depends && is_swapped {
                    return refuse(format!(
                        "the function uses `{name}` before `{}`, and the arguments can depend on each other",
                        wrapper.parameters[earlier].name
                    ));
                }
            }

            earlier_arguments.push((index, kind));
        }

        Ok(())
    }

    fn is_function(&self, node: NodeId) -> bool {
        match self.file.ast.kind(node) {
            NodeKind::Function(_) => true,
            NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => {
                self.types.is_none_or(|analysis| {
                    self.type_variants(node).is_none_or(|variants| {
                        variants.iter().any(|ty| {
                            matches!(
                                analysis.types().get(*ty),
                                Type::Function(_) | Type::Unknown | Type::Any
                            )
                        })
                    })
                })
            }
            _ => false,
        }
    }

    /// Whether a second evaluation costs nothing and gives the same value, not an equal new one.
    fn is_repeatable(&self, node: NodeId) -> bool {
        let ast = self.file.ast;

        ast.descendants(node).all(|node| {
            matches!(
                ast.kind(node),
                NodeKind::Identifier(_)
                    | NodeKind::Member(_)
                    | NodeKind::Index(_)
                    | NodeKind::Literal(_)
                    | NodeKind::Parenthesis(_)
            )
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct ArgumentKind {
    has_effect: bool,
    reads_state: bool,
}

impl ArgumentKind {
    /// The variables of a file are those of the whole program if the file is its entry: any function can change them.
    fn new(events: &[Event], is_function_code: bool) -> Self {
        Self {
            has_effect: events.contains(&Event::Effect),
            reads_state: events.contains(&Event::Read)
                || !is_function_code && events.contains(&Event::Local),
        }
    }

    fn is_variable(self) -> bool {
        self.has_effect || self.reads_state
    }
}
