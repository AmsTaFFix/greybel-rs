use greybel_core::syntax::greybel::{Class, ClassMember};
use greybel_core::{Ast, NodeId, NodeKind};
use greybel_type_analyzer::{DocComment, Query, TypeId};

use super::LibraryFunction;
use crate::protocol::TypeText;

pub(crate) struct LibraryClass {
    pub(crate) name: String,
    pub(crate) extends: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) examples: Vec<String>,
    pub(crate) fields: Vec<LibraryField>,
    /// `create` first, with the constructor's parameters and documentation.
    pub(crate) methods: Vec<LibraryFunction>,
}

pub(crate) struct LibraryField {
    pub(crate) name: String,
    pub(crate) types: Vec<TypeText>,
    pub(crate) description: Option<String>,
    pub(crate) is_static: bool,
}

impl LibraryClass {
    const CONSTRUCTOR: &str = "constructor";
    const CREATE: &str = "create";
    pub(crate) const STATIC_TAG: &str = "static";

    pub(crate) fn read(query: &mut Query<'_>, ast: &Ast, name: &str, ty: TypeId) -> Option<Self> {
        let NodeKind::Chunk(chunk) = ast.kind(ast.root()) else {
            return None;
        };
        let (statement, class) =
            ast.list(chunk.body)
                .iter()
                .find_map(|&statement| match ast.kind(statement) {
                    NodeKind::Class(class) if ast.text(class.name) == Some(name) => {
                        Some((statement, class))
                    }
                    _ => None,
                })?;
        let doc = Self::read_doc(ast, statement);
        let instance = query.member_type(ty, Self::CREATE);
        let instance = query.invocation_type(instance);
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        let mut create = None;

        for (member_name, member, node) in Self::members(ast, class) {
            if member.method {
                let function_name = if member_name == Self::CONSTRUCTOR {
                    Self::CREATE
                } else {
                    member_name
                };
                let member_type = query.member_type(ty, member_name);
                let Some(mut function) = LibraryFunction::read(query, function_name, member_type)
                else {
                    continue;
                };

                function.is_static = member.is_static || member_name == Self::CONSTRUCTOR;

                if member_name == Self::CONSTRUCTOR {
                    function.returns = vec![TypeText::from_name(name)];
                    create = Some(function);
                } else {
                    methods.push(function);
                }

                continue;
            }

            let owner = if member.is_static { ty } else { instance };
            let field_type = query.member_type(owner, member_name);

            fields.push(LibraryField {
                name: member_name.to_owned(),
                types: LibraryFunction::describe(query, field_type),
                description: Self::read_doc(ast, node).and_then(|doc| doc.description),
                is_static: member.is_static,
            });
        }

        let create = create.or_else(|| {
            let create_type = query.member_type(ty, Self::CREATE);
            let mut function = LibraryFunction::read(query, Self::CREATE, create_type)?;

            function.is_static = true;
            function.returns = vec![TypeText::from_name(name)];

            Some(function)
        });

        methods.sort_by(|a, b| a.name.cmp(&b.name));
        fields.sort_by(|a, b| a.name.cmp(&b.name));
        methods.splice(0..0, create);

        Some(Self {
            name: name.to_owned(),
            extends: class
                .base
                .and_then(|base| ast.text(base))
                .map(ToOwned::to_owned),
            description: doc.as_ref().and_then(|doc| doc.description.clone()),
            examples: doc.map(|doc| doc.examples).unwrap_or_default(),
            fields,
            methods,
        })
    }

    fn members<'a>(
        ast: &'a Ast,
        class: &'a Class,
    ) -> impl Iterator<Item = (&'a str, &'a ClassMember, NodeId)> {
        class.members.iter().filter_map(move |member| {
            let NodeKind::Assignment(assignment) = ast.kind(member.assignment) else {
                return None;
            };
            let NodeKind::Member(target) = ast.kind(assignment.variable) else {
                return None;
            };

            Some((ast.text(target.identifier)?, member, member.assignment))
        })
    }

    fn read_doc(ast: &Ast, node: NodeId) -> Option<DocComment> {
        let lines = ast.lines();
        let mut line = lines.line(ast.span(node).start);
        let mut texts = Vec::new();

        while line > 1 {
            line -= 1;

            let Some(comment) = ast.comments.iter().find(|comment| {
                !comment.is_multiline
                    && lines.line(comment.span.start) == line
                    && Self::is_line_start(ast, comment.span.start)
            }) else {
                break;
            };

            texts.push(ast.slice(comment.text_span));
        }

        if texts.is_empty() {
            return None;
        }

        texts.reverse();

        Some(DocComment::parse(&texts))
    }

    fn is_line_start(ast: &Ast, offset: u32) -> bool {
        let source = ast.source().as_bytes();
        let mut index = offset as usize;

        while index > 0 {
            match source[index - 1] {
                b' ' | b'\t' => index -= 1,
                b'\n' | b'\r' => return true,
                _ => return false,
            }
        }

        true
    }
}
