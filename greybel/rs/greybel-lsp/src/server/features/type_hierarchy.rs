use gen_lsp_types as lsp;
use greybel_core::Position;
use greybel_type_analyzer::Analyzer;

use super::{AnalyzedDocument, Server};
use crate::error::Result;
use crate::from_lsp::FromLsp;
use crate::to_lsp::ToLsp;

impl Server {
    /// A class or declared type names its own parent in this same file's text, so only the file's own analysis is
    /// read — unlike `subtypes`, this needs no search of other programs.
    pub(in crate::server) fn prepare_type_hierarchy(
        &mut self,
        params: lsp::TypeHierarchyPrepareParams,
    ) -> Result<Option<Vec<lsp::TypeHierarchyItem>>> {
        let position_params = params.text_document_position_params;
        let Some(document) = AnalyzedDocument::resolve(self, &position_params.text_document.uri)?
        else {
            return Ok(None);
        };
        let position = Position::from_lsp(position_params.position);

        self.check_cancellation()?;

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
        let Some(document) = AnalyzedDocument::resolve(self, &item.uri)? else {
            return Ok(None);
        };
        let position = Position::from_lsp(item.selection_range.start);

        self.check_cancellation()?;

        Ok(Some(
            document
                .analyzer
                .supertypes(&document.uri, position)
                .iter()
                .map(ToLsp::to_lsp)
                .collect(),
        ))
    }

    /// Unlike `supertypes`, a direct subtype is declared elsewhere, so the programs a search for this item's own
    /// name reads are analyzed first.
    pub(in crate::server) fn type_hierarchy_subtypes(
        &mut self,
        params: lsp::TypeHierarchySubtypesParams,
    ) -> Result<Option<Vec<lsp::TypeHierarchyItem>>> {
        let item = params.item;
        let Some(document) = AnalyzedDocument::resolve(self, &item.uri)? else {
            return Ok(None);
        };
        let position = Position::from_lsp(item.selection_range.start);
        let programs = document
            .analyzer
            .search_program_uris(&document.uri, position);

        for programs in programs.chunks(Analyzer::program_parallelism()) {
            self.check_cancellation()?;

            document.analyzer.analyze_programs(programs);
        }

        self.check_cancellation()?;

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
