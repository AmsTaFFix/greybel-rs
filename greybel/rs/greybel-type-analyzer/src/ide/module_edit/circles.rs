use greybel_documents::{ImportKind, Uri};
use rustc_hash::FxHashMap;

use super::{EditRefusal, FileChanges, Result};
use crate::analyzer::Analyzer;

impl<'w> Analyzer<'w> {
    pub(in crate::ide) fn check_circles(self, changes: &[FileChanges<'w>]) -> Result<()> {
        let db = self.workspace().db();
        let mut importers: FxHashMap<Uri, Vec<Uri>> = self.importers(ImportKind::runs_code);

        for change in changes {
            for binding in &change.old_imports {
                if let Some(origins) = importers.get_mut(binding.target.uri(db)) {
                    origins.retain(|origin| origin != change.file.uri);
                }
            }

            for import in &change.new_imports {
                importers
                    .entry(import.uri.clone())
                    .or_default()
                    .push(change.file.uri.clone());
            }
        }

        for change in changes {
            for import in &change.new_imports {
                if let Some(chain) = find_import_chain(&importers, import.uri, change.file.uri) {
                    let chain: Vec<String> = std::iter::once(change.file.uri)
                        .chain(chain)
                        .map(Uri::label)
                        .collect();

                    return Err(EditRefusal::new(format!(
                        "the modules would import each other in a circle: {}",
                        chain.join(" -> ")
                    )));
                }
            }
        }

        Ok(())
    }
}

/// The files from `start` to `end` with each importing the next one.
fn find_import_chain<'a>(
    importers: &'a FxHashMap<Uri, Vec<Uri>>,
    start: &'a Uri,
    end: &'a Uri,
) -> Option<Vec<&'a Uri>> {
    let mut next_files: FxHashMap<&Uri, Option<&Uri>> = FxHashMap::from_iter([(end, None)]);
    let mut queue = vec![end];
    let mut index = 0;

    while let Some(&file) = queue.get(index) {
        index += 1;

        if file == start {
            return Some(
                std::iter::successors(Some(file), |file| next_files.get(file).copied().flatten())
                    .collect(),
            );
        }

        for importer in importers.get(file).into_iter().flatten() {
            next_files.entry(importer).or_insert_with(|| {
                queue.push(importer);

                Some(file)
            });
        }
    }

    None
}
