use gen_lsp_types as lsp;
use greybel_core::Position;

use super::{AnalyzedDocument, Server};
use crate::error::Result;
use crate::from_lsp::FromLsp;
use crate::to_lsp::ToLsp;

impl Server {
    pub(in crate::server) fn prepare_type_hierarchy(
        &mut self,
        params: lsp::TypeHierarchyPrepareParams,
    ) -> Result<Option<Vec<lsp::TypeHierarchyItem>>> {
        let Some((document, position)) =
            AnalyzedDocument::resolve_with_position(self, &params.text_document_position_params)?
        else {
            return Ok(None);
        };
        let items: Vec<lsp::TypeHierarchyItem> = document
            .analyzer
            .prepare_type_hierarchy(&document.uri, position)
            .iter()
            .map(ToLsp::to_lsp)
            .collect();

        Ok((!items.is_empty()).then_some(items))
    }

    pub(in crate::server) fn type_hierarchy_supertypes(
        &mut self,
        params: lsp::TypeHierarchySupertypesParams,
    ) -> Result<Option<Vec<lsp::TypeHierarchyItem>>> {
        let item = params.item;
        let Some(document) = AnalyzedDocument::resolve_with_analysis(self, &item.uri)? else {
            return Ok(None);
        };
        let position = Position::from_lsp(item.selection_range.start);

        Ok(Some(
            document
                .analyzer
                .supertypes(&document.uri, position)
                .iter()
                .map(ToLsp::to_lsp)
                .collect(),
        ))
    }

    pub(in crate::server) fn type_hierarchy_subtypes(
        &mut self,
        params: lsp::TypeHierarchySubtypesParams,
    ) -> Result<Option<Vec<lsp::TypeHierarchyItem>>> {
        let item = params.item;
        let Some(document) = AnalyzedDocument::resolve_with_analysis(self, &item.uri)? else {
            return Ok(None);
        };
        let position = Position::from_lsp(item.selection_range.start);

        Ok(Some(
            document
                .analyzer
                .subtypes(&document.uri, position)
                .iter()
                .map(ToLsp::to_lsp)
                .collect(),
        ))
    }
}
