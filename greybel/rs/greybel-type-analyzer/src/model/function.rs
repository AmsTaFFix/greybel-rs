use std::sync::Arc;

use greybel_core::NodeId;
use greybel_symbols::names::SELF;

use super::{CallContextId, DeclaredId, ScopeId, Site, SlotId};
use crate::annotation::DocComment;
use crate::types::{ApiFunction, TypeId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionData {
    pub site: Site,
    pub context: Option<CallContextId>,
    pub outer_scope: ScopeId,
    pub parameters: Vec<Parameter>,
    pub return_slot: SlotId,
    pub receiver_slot: SlotId,
    pub doc: Option<Arc<DocComment>>,
}

impl FunctionData {
    /// Whether a doc comment gives the type of `parameter`.
    pub(crate) fn has_written_type(&self, parameter: &Parameter) -> bool {
        self.doc
            .as_ref()
            .and_then(|doc| doc.param(&parameter.name))
            .is_some_and(|param| param.ty.is_some())
    }
}

impl FunctionData {
    pub(crate) fn parameters(&self, method: bool) -> &[Parameter] {
        match self.parameters.split_first() {
            Some((first, remainder)) if method && first.name == SELF => remainder,
            _ => &self.parameters,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ApiMethod {
    pub function: ApiFunction,
    pub parameters: Box<[TypeId]>,
    pub returns: TypeId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub node: NodeId,
    pub slot: SlotId,
    pub default: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredFunction {
    pub name: String,
    pub parameters: Vec<DeclaredParameter>,
    pub return_type: TypeId,
    pub mutated_parameter: Option<String>,
    pub generic_source: Option<DeclaredId>,
    pub description: Option<String>,
    pub examples: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeclaredParameter {
    pub name: String,
    pub ty: TypeId,
    pub optional: bool,
    pub description: Option<String>,
}
