mod call_context;
mod custom;
mod function;
mod functions;
mod ids;
mod logs;
mod map;
mod maps;
mod members;
mod scopes;
mod signature;
mod slots;
mod type_scope;

pub use call_context::CallContext;
pub use custom::{CustomType, GenericInstance, TypeDefinition, TypeDefinitionBody};
pub use function::{ApiMethod, DeclaredFunction, DeclaredParameter, FunctionData, Parameter};
use greybel_core::Span;
pub use ids::{
    ApiMethodId, CallContextId, DeclaredId, DocumentIndex, FunctionId, GenericInstanceId, MapId,
    NameId, ScopeId, Site, SlotId, TypeNameId,
};
use indexmap::IndexMap;
use logs::Logs;
pub(crate) use logs::{Dependency, ReadLog};
pub use map::{Key, KeyRef, MapData, MapOrigin};
use members::MemberLinkTarget;
use rustc_hash::{FxBuildHasher, FxHashMap};
pub use signature::{Documentation, ParameterText};
pub(crate) use signature::{FunctionSignature, SignatureParameter, SignatureType};
pub(crate) use slots::SlotList;
pub use type_scope::{TypeName, TypeNameKind, TypeReach, TypeScope};

use crate::layer::{LayeredMap, LayeredSet, LayeredVec};
use crate::types::TypeId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticModel {
    slots: Vec<Option<TypeId>>,
    maps: LayeredVec<MapData>,
    map_ids: LayeredMap<(MapOrigin, Option<CallContextId>), MapId>,
    functions: LayeredVec<FunctionData>,
    function_ids: LayeredMap<(Site, Option<CallContextId>), FunctionId>,
    variables: LayeredVec<IndexMap<NameId, SlotId, FxBuildHasher>>,
    names: LayeredVec<String>,
    name_ids: LayeredMap<String, NameId>,
    custom_types: LayeredVec<CustomType>,
    type_scope: TypeScope,
    class_declarations: LayeredMap<MapId, TypeNameId>,
    type_definitions: Vec<TypeDefinition>,
    declared_functions: LayeredVec<DeclaredFunction>,
    declared_instance_ids: LayeredMap<(DeclaredId, Vec<TypeId>), DeclaredId>,
    signature_ids: LayeredMap<(Vec<DeclaredParameter>, TypeId), DeclaredId>,
    api_methods: LayeredVec<ApiMethod>,
    api_method_ids: LayeredMap<ApiMethod, ApiMethodId>,
    generic_instances: LayeredVec<GenericInstance>,
    generic_instance_ids: LayeredMap<GenericInstance, GenericInstanceId>,
    call_contexts: LayeredVec<CallContext>,
    call_context_ids: LayeredMap<CallContext, CallContextId>,
    call_context_counts: LayeredMap<FunctionId, usize>,
    singleton_types: FxHashMap<&'static str, TypeId>,
    guard_types: LayeredMap<FunctionId, TypeId>,
    module_scopes: LayeredSet<FunctionId>,
    member_declarations: LayeredMap<SlotId, Vec<(DocumentIndex, Span)>>,
    member_links: LayeredMap<SlotId, Vec<MemberLinkTarget>>,
    logs: Logs,
}

impl Default for SemanticModel {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            maps: LayeredVec::default(),
            map_ids: LayeredMap::default(),
            functions: LayeredVec::default(),
            function_ids: LayeredMap::default(),
            variables: std::iter::once(IndexMap::default()).collect(),
            names: LayeredVec::default(),
            name_ids: LayeredMap::default(),
            custom_types: LayeredVec::default(),
            type_scope: TypeScope::default(),
            class_declarations: LayeredMap::default(),
            type_definitions: Vec::new(),
            declared_functions: LayeredVec::default(),
            declared_instance_ids: LayeredMap::default(),
            signature_ids: LayeredMap::default(),
            api_methods: LayeredVec::default(),
            api_method_ids: LayeredMap::default(),
            generic_instances: LayeredVec::default(),
            generic_instance_ids: LayeredMap::default(),
            call_contexts: LayeredVec::default(),
            call_context_ids: LayeredMap::default(),
            call_context_counts: LayeredMap::default(),
            singleton_types: FxHashMap::default(),
            guard_types: LayeredMap::default(),
            module_scopes: LayeredSet::default(),
            member_declarations: LayeredMap::default(),
            member_links: LayeredMap::default(),
            logs: Logs::default(),
        }
    }
}

impl SemanticModel {
    /// Makes later copies of the model cheap.
    pub(crate) fn share(&mut self) {
        self.maps.share();
        self.map_ids.share();
        self.functions.share();
        self.function_ids.share();
        self.variables.share();
        self.names.share();
        self.name_ids.share();
        self.custom_types.share();
        self.type_scope.share();
        self.class_declarations.share();
        self.declared_functions.share();
        self.declared_instance_ids.share();
        self.signature_ids.share();
        self.api_methods.share();
        self.api_method_ids.share();
        self.generic_instances.share();
        self.generic_instance_ids.share();
        self.call_contexts.share();
        self.call_context_ids.share();
        self.call_context_counts.share();
        self.guard_types.share();
        self.module_scopes.share();
        self.member_declarations.share();
        self.member_links.share();
    }

    /// For a program that continues from a shared model: `link_members` links all members again, and the limit of call
    /// contexts counts those of the program.
    pub(crate) fn forget_program_state(&mut self) {
        self.member_links.clear();
        self.call_context_counts.clear();
    }
}
