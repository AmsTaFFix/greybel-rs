use greybel_core::{NodeId, Span};

use super::Inference;
use crate::annotation::{CommentBlock, PropertyDoc, TypeDoc, TypeExpr};
use crate::model::{
    CustomType, DeclaredFunction, DeclaredId, DeclaredParameter, DocumentIndex, GenericInstance,
    GenericInstanceId, Key, KeyRef, MapId, MapOrigin, SlotId, TypeNameKind,
};
use crate::types::{FunctionRef, Type, TypeId};

pub(super) struct TypeDeclaration {
    pub(super) document: DocumentIndex,
    pub(super) span: Span,
    pub(super) map: MapId,
    doc: TypeDoc,
    names: MemberNameTable,
    functions: Vec<DeclaredId>,
}

pub(super) struct TypeSource {
    pub(super) span: Span,
    pub(super) name_span: Span,
    pub(super) doc: TypeDoc,
    pub(super) names: MemberNameTable,
}

/// Name spans parallel to `TypeDoc::properties` and `TypeDoc::functions`.
#[derive(Default)]
pub(super) struct MemberNameTable {
    /// One span per `PropertyDoc::path` segment.
    pub(super) properties: Vec<Vec<Span>>,
    pub(super) functions: Vec<Span>,
}

impl MemberNameTable {
    fn from_comment(block: &CommentBlock, doc: &TypeDoc) -> Self {
        let properties = doc
            .properties
            .iter()
            .map(|property| {
                property
                    .path_positions
                    .iter()
                    .map(|&position| block.span_of(position))
                    .collect()
            })
            .collect();
        let functions = doc
            .functions
            .iter()
            .map(|function| block.span_of(function.name_position))
            .collect();

        Self {
            properties,
            functions,
        }
    }
}

impl Inference<'_> {
    pub(super) fn declare_types(&mut self) {
        for document in 0..self.program.documents.len() {
            let index =
                DocumentIndex::try_from(document).expect("value fits the target integer type");
            let sources: Vec<TypeSource> = self
                .collect_comment_types(document)
                .into_iter()
                .chain(self.collect_type_statements(document))
                .collect();

            for source in sources {
                let TypeSource {
                    span,
                    name_span,
                    doc,
                    names,
                } = source;

                if !doc.virtual_type && self.program.api.class_name(&doc.name).is_some() {
                    continue;
                }

                let custom_map = self
                    .model
                    .custom_types()
                    .find(|ty| ty.document == index && ty.name == doc.name)
                    .map(|ty| ty.map);
                let map = match custom_map {
                    Some(map) => map,
                    None => {
                        let name = self.model.insert_name(&doc.name);
                        let map = self.model.insert_map(MapOrigin::Custom {
                            name,
                            document: index,
                        });

                        self.model.add_custom_type(CustomType {
                            name: doc.name.clone(),
                            map,
                            document: index,
                            span,
                            type_parameters: doc.type_parameters.clone(),
                            description: doc.description.clone(),
                        });

                        map
                    }
                };
                let id =
                    self.insert_type_name(index, doc.name.clone(), TypeNameKind::Custom, name_span);

                self.model.type_scope_mut().get_mut(id).map = Some(map);

                let functions = doc
                    .functions
                    .iter()
                    .map(|function| {
                        self.model.add_declared_function(DeclaredFunction {
                            name: function.name.clone(),
                            parameters: Vec::new(),
                            return_type: TypeId::UNKNOWN,
                            mutated_parameter: function.mutated_parameter.clone(),
                            generic_source: None,
                            description: function.description.clone(),
                            examples: function.examples.clone(),
                        })
                    })
                    .collect();

                self.declarations.custom_types.push(TypeDeclaration {
                    document: index,
                    span,
                    map,
                    doc,
                    names,
                    functions,
                });
            }
        }
    }

    fn collect_comment_types(&self, document: usize) -> Vec<TypeSource> {
        self.program.documents[document]
            .comments
            .blocks
            .iter()
            .flat_map(|block| {
                block.doc.types.iter().map(|doc| {
                    let span = block.spans[doc.line];

                    TypeSource {
                        span,
                        name_span: span,
                        doc: doc.clone(),
                        names: MemberNameTable::from_comment(block, doc),
                    }
                })
            })
            .collect()
    }

    pub(super) fn define_types(&mut self) {
        let declarations = std::mem::take(&mut self.declarations.custom_types);

        for declaration in &declarations {
            let previous = (self.position.document, self.position.scope);

            self.position.document = declaration.document;
            self.position.scope = self.program.top_level_scope(declaration.document);

            let depth = self.position.type_parameters.len();
            let type_parameters = self.type_parameters(&declaration.doc.type_parameters);

            self.position.type_parameters.extend(type_parameters);
            self.define_type(declaration);
            self.position.type_parameters.truncate(depth);
            (self.position.document, self.position.scope) = previous;
        }

        self.declarations.custom_types = declarations;
    }

    fn define_type(&mut self, declaration: &TypeDeclaration) {
        let doc = &declaration.doc;
        let map = declaration.map;

        if let Some(extends) = &doc.extends {
            let parent = self.resolve_type(extends);
            let slot = self.model.map(map).isa;
            let ty = self.object_type(map);

            self.widen(slot, parent);
            self.add_conformance(ty, parent);
        }

        for (property, names) in doc.properties.iter().zip(&declaration.names.properties) {
            let has_children = doc.properties.iter().any(|other| {
                other.path.len() > property.path.len() && other.path.starts_with(&property.path)
            });

            self.define_property(map, property, names, has_children);

            if let [name] = &property.path[..] {
                self.declarations
                    .add_member_flags(map, name, property.readonly, property.optional);
            }
        }

        for ((function, &id), &name) in doc
            .functions
            .iter()
            .zip(&declaration.functions)
            .zip(&declaration.names.functions)
        {
            let parameters = function
                .params
                .iter()
                .map(|param| DeclaredParameter {
                    name: param.name.clone(),
                    ty: param
                        .ty
                        .as_ref()
                        .map_or(TypeId::ANY, |ty| self.resolve_type(ty)),
                    optional: param.optional,
                    description: param.description.clone(),
                })
                .collect();
            let returns = function
                .returns
                .as_ref()
                .map_or(TypeId::ANY, |ty| self.resolve_type(ty));
            let declared_function = self.model.declared_function_mut(id);

            declared_function.parameters = parameters;
            declared_function.return_type = returns;

            let value = self.types.function(FunctionRef::Signature(id));
            let slot = self.model.insert_entry(map, KeyRef::String(&function.name));

            self.model
                .add_member_declaration(slot, declaration.document, name);
            self.widen(slot, value);
        }
    }

    fn define_property(
        &mut self,
        map: MapId,
        property: &PropertyDoc,
        names: &[Span],
        has_children: bool,
    ) {
        let document = self.position.document;
        let mut owner = map;
        let (last, path) = property.path.split_last().expect("properties have a name");
        let (&last_name, path_names) = names.split_last().expect("properties have a name");

        for (segment, &name) in path.iter().zip(path_names) {
            let child_map = self.insert_nested_map(owner, segment);
            let object = self.object_type(child_map);
            let slot = self.model.insert_entry(owner, KeyRef::String(segment));

            self.model.add_member_declaration(slot, document, name);
            self.widen(slot, object);
            owner = child_map;
        }

        let mut ty = self.resolve_type(&property.ty);

        if has_children {
            let variants: Vec<TypeId> = self
                .types
                .variants(ty)
                .filter(|&variant| !matches!(self.types.get(variant), Type::Map { .. }))
                .collect();

            ty = self.types.union_all(variants);

            let child_map = self.insert_nested_map(owner, last);
            let object = self.object_type(child_map);

            ty = self.types.union(ty, object);
        }

        let slot = self.model.insert_entry(owner, KeyRef::String(last));

        self.model.add_member_declaration(slot, document, last_name);
        self.declarations.property_slots.insert(slot);
        self.widen(slot, ty);
    }

    fn insert_nested_map(&mut self, owner: MapId, name: &str) -> MapId {
        let name = self.model.insert_name(name);

        self.model.insert_map(MapOrigin::NestedKey { owner, name })
    }

    pub(super) fn custom_type(&mut self, map: MapId, arguments: Vec<TypeId>) -> TypeId {
        if arguments.is_empty() {
            return self.object_type(map);
        }

        self.instantiate(map, arguments)
    }

    pub(super) fn instantiate(&mut self, generic: MapId, arguments: Vec<TypeId>) -> TypeId {
        let id = self
            .model
            .insert_generic_instance(GenericInstance { generic, arguments });
        let map = self.model.insert_map(MapOrigin::GenericInstance(id));

        if self.pass.visits.generic_instances.insert(id) {
            self.fill_instance(id, map);
        }

        self.object_type(map)
    }

    fn fill_instance(&mut self, id: GenericInstanceId, map: MapId) {
        let GenericInstance { generic, arguments } = self.model.generic_instance(id).clone();
        let type_parameters = self
            .model
            .custom_type_of(generic)
            .map(|ty| ty.type_parameters.clone())
            .unwrap_or_default();
        let bindings = type_parameters
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                (
                    parameter.as_str().into(),
                    arguments.get(index).copied().unwrap_or(TypeId::ANY),
                )
            })
            .collect();
        let data = self.model.map(generic);
        let entries: Vec<(Key, SlotId)> = data
            .entries
            .iter()
            .map(|(key, &slot)| (key.clone(), slot))
            .collect();
        let parent = self.model.slot_type(data.isa);

        for (key, generic_slot) in entries {
            let ty = self.substitute(self.model.slot_type(generic_slot), &bindings);
            let slot = self.model.insert_entry(map, key.as_key_ref());

            if self.declarations.property_slots.contains(&generic_slot) {
                self.declarations.property_slots.insert(slot);
            }

            self.widen(slot, ty);
        }

        let parent = self.substitute(parent, &bindings);
        let slot = self.model.map(map).isa;

        self.widen(slot, parent);
    }

    pub(super) fn custom_type_at(&mut self, node: NodeId) -> Option<TypeId> {
        let name = self
            .doc_at(node)?
            .types
            .iter()
            .find(|ty| !ty.virtual_type)?
            .name
            .clone();

        if let Some(ty) = self.model.custom_type(self.position.document, &name) {
            let map = ty.map;

            return Some(self.object_type(map));
        }

        Some(self.resolve_type(&TypeExpr::Name {
            name,
            arguments: Vec::new(),
        }))
    }
}
