use greybel_core::NodeId;

use crate::layer::LayeredVec;
use crate::model::{DocumentIndex, Site};
use crate::types::{TypeId, TypeTable};

pub(crate) struct NodeTypeTable {
    types: LayeredVec<Vec<Option<TypeId>>>,
    log: Vec<(DocumentIndex, NodeId, Option<TypeId>)>,
    repeatable_loops: usize,
}

impl NodeTypeTable {
    pub(crate) fn new(node_counts: impl Iterator<Item = usize>) -> Self {
        Self {
            types: node_counts.map(|count| vec![None; count]).collect(),
            log: Vec::new(),
            repeatable_loops: 0,
        }
    }

    /// The types of a program whose first documents are those of `types`.
    pub(crate) fn with_shared(
        mut types: LayeredVec<Vec<Option<TypeId>>>,
        node_counts: impl Iterator<Item = usize>,
    ) -> Self {
        for count in node_counts {
            types.push(vec![None; count]);
        }

        Self {
            types,
            log: Vec::new(),
            repeatable_loops: 0,
        }
    }

    pub(crate) fn get(&self, site: Site) -> Option<TypeId> {
        self.types[site.document as usize]
            .get(site.node.index())
            .copied()
            .flatten()
    }

    pub(crate) fn clear(&mut self) {
        for document in 0..self.types.len() {
            self.clear_document(document);
        }
    }

    fn clear_document(&mut self, document: usize) {
        self.types[document].fill(None);
    }

    pub(crate) fn clear_nodes(
        &mut self,
        document: DocumentIndex,
        nodes: impl Iterator<Item = NodeId>,
    ) {
        let types = &mut self.types[document as usize];

        for node in nodes {
            types[node.index()] = None;
        }
    }

    pub(crate) fn register(&mut self, types: &mut TypeTable, site: Site, ty: TypeId) {
        let node_type = &mut self.types[site.document as usize][site.node.index()];

        if self.repeatable_loops > 0 {
            self.log.push((site.document, site.node, *node_type));
        }

        *node_type = Some(match *node_type {
            Some(previous) => types.union(previous, ty),
            None => ty,
        });
    }

    pub(crate) fn rollback_point(&self) -> usize {
        self.log.len()
    }

    pub(crate) fn roll_back(&mut self, point: usize) {
        for (document, node, node_type) in self.log.drain(point..).rev() {
            self.types[document as usize][node.index()] = node_type;
        }
    }

    pub(crate) fn enter_repeatable_loop(&mut self) {
        self.repeatable_loops += 1;
    }

    pub(crate) fn exit_repeatable_loop(&mut self) {
        self.repeatable_loops -= 1;
        if self.repeatable_loops == 0 {
            self.log.clear();
        }
    }

    pub(crate) fn take(&mut self) -> LayeredVec<Vec<Option<TypeId>>> {
        std::mem::take(&mut self.types)
    }
}
