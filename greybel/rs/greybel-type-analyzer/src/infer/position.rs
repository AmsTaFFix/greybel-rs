use std::mem;

use greybel_core::NodeId;

use super::pass::Unit;
use crate::analysis::ReferenceTable;
use crate::model::{CallContextId, DocumentIndex, MapId, ScopeId, Site};
use crate::types::TypeId;

pub(crate) struct Position {
    pub document: DocumentIndex,
    pub scope: ScopeId,
    pub unit: Unit,
    pub context: ContextState,
    pub custom_map: Option<(Site, MapId)>,
    pub type_parameters: Vec<(String, TypeId)>,
    pub implicit_generics: bool,
    pub is_once_file: bool,
}

#[derive(Default)]
pub(crate) struct ContextState {
    pub current: Option<CallContextId>,
    pub depth: usize,
    pub height: usize,
    pub spare_references: Vec<ReferenceTable>,
}

pub(crate) struct CallerPosition {
    document: DocumentIndex,
    context: Option<CallContextId>,
    custom_map: Option<(Site, MapId)>,
    type_parameters: Vec<(String, TypeId)>,
}

impl Position {
    pub(crate) fn new(document: DocumentIndex) -> Self {
        Self {
            document,
            scope: ScopeId::Global,
            unit: None,
            context: ContextState::default(),
            custom_map: None,
            type_parameters: Vec::new(),
            implicit_generics: false,
            is_once_file: false,
        }
    }

    pub(crate) fn site(&self, node: NodeId) -> Site {
        Site {
            document: self.document,
            node,
        }
    }

    pub(crate) fn enter_call_context(
        &mut self,
        id: CallContextId,
        document: DocumentIndex,
    ) -> CallerPosition {
        let caller = CallerPosition {
            type_parameters: mem::take(&mut self.type_parameters),
            custom_map: self.custom_map.take(),
            context: self.context.current.replace(id),
            document: mem::replace(&mut self.document, document),
        };

        self.context.depth += 1;

        caller
    }

    pub(crate) fn exit_call_context(&mut self, caller: CallerPosition) {
        self.context.depth -= 1;
        self.document = caller.document;
        self.context.current = caller.context;
        self.custom_map = caller.custom_map;
        self.type_parameters = caller.type_parameters;
    }
}
