use meta_utils::{DEFAULT_LANGUAGE, LocalizedDefinition, Signature};

use crate::catalog::ApiCatalog;
use crate::code_highlighter::CodeHighlighter;
use crate::markdown::{LinkTable, MarkdownReader};
use crate::protocol::{Argument, Block, Literal, Member, MemberKind, Section, TypeText};

pub(super) struct SectionWriter<'a> {
    catalog: &'a ApiCatalog,
    links: &'a LinkTable,
    highlighter: &'a CodeHighlighter,
}

impl<'a> SectionWriter<'a> {
    pub(super) const fn new(
        catalog: &'a ApiCatalog,
        links: &'a LinkTable,
        highlighter: &'a CodeHighlighter,
    ) -> Self {
        Self {
            catalog,
            links,
            highlighter,
        }
    }

    pub(super) fn sections(&self) -> Vec<Section> {
        self.catalog
            .reference_types()
            .iter()
            .map(|signature| self.write_section(signature))
            .collect()
    }

    pub(super) fn parse_blocks(&self, text: &str) -> Vec<Block> {
        MarkdownReader::new(self.links, self.highlighter).read(text)
    }

    pub(super) fn parse_blocks_with_names(&self, text: &str, owner: &str) -> Vec<Block> {
        MarkdownReader::new(self.links, self.highlighter)
            .enable_name_links(owner)
            .read(text)
    }

    pub(super) fn write_section(&self, signature: &Signature) -> Section {
        let type_description = signature
            .descriptions(DEFAULT_LANGUAGE)
            .and_then(|table| table.type_description());
        let mut names: Vec<&String> = signature
            .public_definitions()
            .map(|(name, _)| name)
            .collect();

        names.sort();

        Section {
            name: signature.type_name().to_owned(),
            extends: signature.extends().map(str::to_owned),
            description: type_description
                .map(|description| self.parse_blocks(description.text()))
                .unwrap_or_default()
                .into_iter()
                .chain(
                    signature
                        .class_id_description()
                        .map(|text| self.parse_blocks(&text))
                        .unwrap_or_default(),
                )
                .collect(),
            example: type_description
                .and_then(|description| description.example())
                .map(|lines| self.highlighter.highlight_lines(lines))
                .unwrap_or_default(),
            members: names
                .into_iter()
                .filter_map(|name| signature.definition(name, DEFAULT_LANGUAGE))
                .map(|member| self.write_member(&member))
                .collect(),
            alias: None,
            binding: None,
            exports: Vec::new(),
        }
    }

    fn write_member(&self, member: &LocalizedDefinition<'_>) -> Member {
        let definition = member.definition();
        let kind = match definition.as_function() {
            Some(function) => MemberKind::Function {
                arguments: function
                    .arguments()
                    .iter()
                    .map(|argument| Argument {
                        name: argument.label().to_owned(),
                        optional: argument.is_optional(),
                        types: argument
                            .types()
                            .iter()
                            .map(TypeText::from_type_meta)
                            .collect(),
                        default: argument.default().map(Literal::from),
                    })
                    .collect(),
                returns: function
                    .returns()
                    .iter()
                    .map(TypeText::from_type_meta)
                    .collect(),
                return_variations: self
                    .catalog
                    .container()
                    .variations()
                    .resolve(function.return_variations())
                    .expect("the bundled data's variation groups exist (its data tests check them)")
                    .iter()
                    .map(Literal::from)
                    .collect(),
            },
            None => MemberKind::Value {
                r#type: TypeText::from_type_meta(definition.type_meta()),
            },
        };

        Member {
            name: member.name().to_owned(),
            tags: definition.tags().to_vec(),
            kind,
            description: member
                .description()
                .map(|text| self.parse_blocks(text))
                .unwrap_or_default(),
            example: member
                .example()
                .map(|lines| self.highlighter.highlight_lines(lines))
                .unwrap_or_default(),
        }
    }
}
