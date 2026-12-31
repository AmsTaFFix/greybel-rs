use greybel_type_analyzer::{FunctionDoc, PropertyDoc, TypeDefinition, TypeDefinitionBody};

use super::section_writer::SectionWriter;
use crate::code_highlighter::CodeHighlighter;
use crate::library::{LibraryClass, LibraryField, LibraryFunction, LibraryModule, LibraryPage};
use crate::protocol::{Argument, Block, Member, MemberKind, Section, TypeText};

pub(super) struct LibraryWriter<'a> {
    sections: &'a SectionWriter<'a>,
    highlighter: &'a CodeHighlighter,
}

impl<'a> LibraryWriter<'a> {
    pub(super) const fn new(
        sections: &'a SectionWriter<'a>,
        highlighter: &'a CodeHighlighter,
    ) -> Self {
        Self {
            sections,
            highlighter,
        }
    }

    pub(super) fn write(&self, pages: &[LibraryPage<'_>]) -> Vec<Section> {
        pages
            .iter()
            .map(|page| match page {
                LibraryPage::Module(module) => self.write_module(module),
                LibraryPage::Type { definition, .. } => self.write_type(definition),
                LibraryPage::ModuleClass { class, .. } => self.write_class(class),
                LibraryPage::Class { signature, .. } => self.sections.write_section(signature),
            })
            .collect()
    }

    fn write_module(&self, module: &LibraryModule) -> Section {
        Section {
            name: module.name.clone(),
            extends: None,
            description: self.parse_blocks(module.description.as_deref(), &module.name),
            example: module
                .binding
                .as_ref()
                .map(|binding| {
                    let import = format!("#import {binding} from \"{}\"", module.name);

                    if module.examples.is_empty() {
                        self.highlighter.highlight_code(&import)
                    } else {
                        self.highlighter.highlight_code(&module.examples.join("\n"))
                    }
                })
                .unwrap_or_default(),
            members: Self::sort_members(
                module
                    .functions
                    .iter()
                    .map(|function| self.write_function(function, &module.name))
                    .chain(
                        module
                            .values
                            .iter()
                            .map(|value| self.write_field(value, &module.name)),
                    )
                    .collect(),
            ),
            alias: None,
            binding: module.binding.clone(),
            exports: module.exports.clone(),
        }
    }

    fn write_class(&self, class: &LibraryClass) -> Section {
        Section {
            name: class.name.clone(),
            extends: class.extends.clone(),
            description: self.parse_blocks(class.description.as_deref(), &class.name),
            example: if class.examples.is_empty() {
                Vec::new()
            } else {
                self.highlighter.highlight_code(&class.examples.join("\n"))
            },
            members: class
                .methods
                .iter()
                .take(1)
                .map(|function| self.write_function(function, &class.name))
                .chain(Self::sort_members(
                    class
                        .fields
                        .iter()
                        .map(|field| self.write_field(field, &class.name))
                        .chain(
                            class
                                .methods
                                .iter()
                                .skip(1)
                                .map(|function| self.write_function(function, &class.name)),
                        )
                        .collect(),
                ))
                .collect(),
            alias: None,
            binding: None,
            exports: Vec::new(),
        }
    }

    fn sort_members(mut members: Vec<Member>) -> Vec<Member> {
        members.sort_by(|a, b| a.name.cmp(&b.name));

        members
    }

    fn write_field(&self, field: &LibraryField, owner: &str) -> Member {
        Member {
            name: field.name.clone(),
            tags: Self::write_tags(field.is_static),
            kind: MemberKind::Value {
                r#type: TypeText::join_union(&field.types),
            },
            description: self.parse_blocks(field.description.as_deref(), owner),
            example: Vec::new(),
        }
    }

    fn write_tags(is_static: bool) -> Vec<String> {
        if is_static {
            vec![LibraryClass::STATIC_TAG.to_owned()]
        } else {
            Vec::new()
        }
    }

    fn write_function(&self, function: &LibraryFunction, owner: &str) -> Member {
        Member {
            name: function.name.clone(),
            tags: Self::write_tags(function.is_static),
            kind: MemberKind::Function {
                arguments: function.arguments.clone(),
                returns: function.returns.clone(),
                return_variations: Vec::new(),
            },
            description: self.parse_blocks(function.description.as_deref(), owner),
            example: if function.examples.is_empty() {
                Vec::new()
            } else {
                self.highlighter
                    .highlight_code(&function.examples.join("\n"))
            },
        }
    }

    fn write_type(&self, definition: &TypeDefinition) -> Section {
        let (extends, alias, mut members) = match &definition.body {
            TypeDefinitionBody::Alias(expr) => {
                (None, Some(TypeText::from_type_expr(expr)), Vec::new())
            }
            TypeDefinitionBody::Members(doc) => (
                doc.extends.as_ref().map(ToString::to_string),
                None,
                doc.properties
                    .iter()
                    .map(|property| self.write_property(property, &definition.name))
                    .chain(
                        doc.functions
                            .iter()
                            .map(|function| self.write_method(function, &definition.name)),
                    )
                    .collect(),
            ),
        };

        members.sort_by(|a: &Member, b| a.name.cmp(&b.name));

        Section {
            name: definition.name.clone(),
            extends,
            description: self.parse_blocks(definition.description.as_deref(), &definition.name),
            example: if definition.examples.is_empty() {
                Vec::new()
            } else {
                self.highlighter
                    .highlight_code(&definition.examples.join("\n"))
            },
            members,
            alias,
            binding: None,
            exports: Vec::new(),
        }
    }

    fn write_property(&self, property: &PropertyDoc, owner: &str) -> Member {
        Member {
            name: property.path.join("."),
            tags: Vec::new(),
            kind: MemberKind::Value {
                r#type: TypeText::from_type_expr(&property.ty),
            },
            description: self.parse_blocks(property.description.as_deref(), owner),
            example: Vec::new(),
        }
    }

    fn write_method(&self, function: &FunctionDoc, owner: &str) -> Member {
        Member {
            name: function.name.clone(),
            tags: Vec::new(),
            kind: MemberKind::Function {
                arguments: function
                    .params
                    .iter()
                    .map(|param| Argument {
                        name: param.name.clone(),
                        optional: param.optional,
                        types: param
                            .ty
                            .as_ref()
                            .map(TypeText::from_alternatives)
                            .unwrap_or_default(),
                        default: None,
                    })
                    .collect(),
                returns: function
                    .returns
                    .as_ref()
                    .map(TypeText::from_alternatives)
                    .unwrap_or_default(),
                return_variations: Vec::new(),
            },
            description: self.parse_blocks(function.description.as_deref(), owner),
            example: if function.examples.is_empty() {
                Vec::new()
            } else {
                self.highlighter
                    .highlight_code(&function.examples.join("\n"))
            },
        }
    }

    fn parse_blocks(&self, text: Option<&str>, owner: &str) -> Vec<Block> {
        text.map(|text| self.sections.parse_blocks_with_names(text, owner))
            .unwrap_or_default()
    }
}
