mod call_context;
mod custom;
mod function;
mod functions;
mod ids;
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
pub use map::{Key, KeyRef, MapData, MapOrigin};
use members::MemberLinkTarget;
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};
pub use signature::{Documentation, ParameterText};
pub(crate) use signature::{FunctionSignature, SignatureParameter, SignatureType};
pub(crate) use slots::SlotList;
pub use type_scope::{TypeName, TypeNameKind, TypeReach, TypeScope};

use crate::types::TypeId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticModel {
    slots: Vec<Option<TypeId>>,
    maps: Vec<MapData>,
    map_ids: FxHashMap<(MapOrigin, Option<CallContextId>), MapId>,
    functions: Vec<FunctionData>,
    function_ids: FxHashMap<(Site, Option<CallContextId>), FunctionId>,
    variables: Vec<IndexMap<NameId, SlotId, FxBuildHasher>>,
    names: Vec<String>,
    name_ids: FxHashMap<String, NameId>,
    custom_types: Vec<CustomType>,
    type_scope: TypeScope,
    class_declarations: FxHashMap<MapId, TypeNameId>,
    type_definitions: Vec<TypeDefinition>,
    declared_functions: Vec<DeclaredFunction>,
    declared_instance_ids: FxHashMap<(DeclaredId, Vec<TypeId>), DeclaredId>,
    signature_ids: FxHashMap<(Vec<DeclaredParameter>, TypeId), DeclaredId>,
    api_methods: Vec<ApiMethod>,
    api_method_ids: FxHashMap<ApiMethod, ApiMethodId>,
    generic_instances: Vec<GenericInstance>,
    generic_instance_ids: FxHashMap<GenericInstance, GenericInstanceId>,
    call_contexts: Vec<CallContext>,
    call_context_ids: FxHashMap<CallContext, CallContextId>,
    call_context_counts: FxHashMap<FunctionId, usize>,
    singleton_types: FxHashMap<&'static str, TypeId>,
    guard_types: FxHashMap<FunctionId, TypeId>,
    module_scopes: FxHashSet<FunctionId>,
    member_declarations: FxHashMap<SlotId, Vec<(DocumentIndex, Span)>>,
    member_links: FxHashMap<SlotId, Vec<MemberLinkTarget>>,
}

impl Default for SemanticModel {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            maps: Vec::new(),
            map_ids: FxHashMap::default(),
            functions: Vec::new(),
            function_ids: FxHashMap::default(),
            variables: vec![IndexMap::default()],
            names: Vec::new(),
            name_ids: FxHashMap::default(),
            custom_types: Vec::new(),
            type_scope: TypeScope::default(),
            class_declarations: FxHashMap::default(),
            type_definitions: Vec::new(),
            declared_functions: Vec::new(),
            declared_instance_ids: FxHashMap::default(),
            signature_ids: FxHashMap::default(),
            api_methods: Vec::new(),
            api_method_ids: FxHashMap::default(),
            generic_instances: Vec::new(),
            generic_instance_ids: FxHashMap::default(),
            call_contexts: Vec::new(),
            call_context_ids: FxHashMap::default(),
            call_context_counts: FxHashMap::default(),
            singleton_types: FxHashMap::default(),
            guard_types: FxHashMap::default(),
            module_scopes: FxHashSet::default(),
            member_declarations: FxHashMap::default(),
            member_links: FxHashMap::default(),
        }
    }
}
