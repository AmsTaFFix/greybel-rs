use greybel_documents::SourceFile;
use greybel_library::Library;
use rustc_hash::FxHashSet;

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;

impl<'w> Analyzer<'w> {
    pub(crate) fn unreachable_analyses(
        self,
        known_files: &FxHashSet<SourceFile>,
        member_names: &FxHashSet<&str>,
    ) -> Vec<&'w Analysis> {
        if member_names.is_empty() {
            return Vec::new();
        }

        let db = self.workspace().db();
        let importers = self.importers(|_| true);
        let mut known_files = known_files.clone();
        let mut candidates: Vec<SourceFile> = self
            .workspace()
            .files()
            .filter(|file| {
                file.text(db).is_some()
                    && !Library::is_module(file.uri(db))
                    && !known_files.contains(file)
            })
            .collect();
        let mut analyses = Vec::new();

        candidates.sort_by_key(|file| importers.contains_key(file.uri(db)));

        for root in candidates {
            if known_files.contains(&root) {
                continue;
            }

            let files: Vec<SourceFile> = self
                .import_closure(std::slice::from_ref(root.uri(db)))
                .iter()
                .filter_map(|uri| self.workspace().file(uri))
                .collect();
            let has_member_name = files.iter().any(|file| {
                !known_files.contains(file)
                    && file
                        .text(db)
                        .as_ref()
                        .is_some_and(|text| member_names.iter().any(|name| text.contains(name)))
            });

            known_files.extend(files);

            if has_member_name && let Some(analysis) = self.file_analysis(root) {
                known_files.extend(analysis.documents().iter().copied());
                analyses.push(analysis);
            }
        }

        analyses
    }
}
