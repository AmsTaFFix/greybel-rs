use greybel_documents::{ImportKind, SourceFile, Uri};
use rustc_hash::{FxHashMap, FxHashSet};

use super::Analyzer;
use crate::sidx::FileIndex;

impl<'w> Analyzer<'w> {
    pub(super) fn contains(self, uri: &Uri) -> bool {
        self.workspace.file(uri).is_some() || self.sidx.is_some_and(|sidx| sidx.contains(uri))
    }

    /// Unlike `contains`, `false` for a removed file: its `SourceFile` stays in the workspace without text.
    pub(super) fn has_source(self, uri: &Uri) -> bool {
        self.is_resident(uri) || self.sidx.is_some_and(|sidx| sidx.contains(uri))
    }

    fn is_resident(self, uri: &Uri) -> bool {
        self.workspace.text(uri).is_some()
    }

    pub(crate) fn sidx(self) -> impl Iterator<Item = (&'w Uri, &'w FileIndex)> {
        self.sidx
            .into_iter()
            .flat_map(|sidx| sidx.iter())
            .filter(move |(uri, _)| !self.is_resident(uri))
    }

    fn graph_uris(self) -> Vec<Uri> {
        let db = self.workspace.db();
        let resident = self
            .workspace
            .files()
            .filter(|file| file.text(db).is_some())
            .map(|file| file.uri(db).clone());
        let sidx_uris = self.sidx().map(|(uri, _)| uri.clone());

        resident.chain(sidx_uris).collect()
    }

    fn imports_of(self, uri: &Uri) -> Vec<(ImportKind, Uri)> {
        let db = self.workspace.db();

        if let Some(file) = self.workspace.file(uri)
            && file.text(db).is_some()
        {
            return file
                .resolved_imports(db)
                .iter()
                .map(|&(kind, target)| (kind, target.uri(db).clone()))
                .collect();
        }

        self.sidx
            .and_then(|sidx| sidx.get(uri))
            .map(|file_index| file_index.imports().to_vec())
            .unwrap_or_default()
    }

    pub(crate) fn importers(
        self,
        include: impl Fn(ImportKind) -> bool,
    ) -> FxHashMap<Uri, Vec<Uri>> {
        let mut importers: FxHashMap<Uri, Vec<Uri>> = FxHashMap::default();

        for origin in self.graph_uris() {
            for (kind, target) in self.imports_of(&origin) {
                if include(kind) && target != origin {
                    importers.entry(target).or_default().push(origin.clone());
                }
            }
        }

        for origins in importers.values_mut() {
            origins.sort();
            origins.dedup();
        }

        importers
    }

    pub(crate) fn dependent_uris(self, uri: &Uri) -> Vec<Uri> {
        Self::dependents_in(&self.importers(|_| true), uri)
    }

    pub(super) fn dependents_in(importers: &FxHashMap<Uri, Vec<Uri>>, uri: &Uri) -> Vec<Uri> {
        let mut known_uris: FxHashSet<&Uri> = FxHashSet::from_iter([uri]);
        let mut uris = vec![uri.clone()];
        let mut next = 0;

        while let Some(current) = uris.get(next).cloned() {
            next += 1;

            for dependent in importers.get(&current).into_iter().flatten() {
                if known_uris.insert(dependent) {
                    uris.push(dependent.clone());
                }
            }
        }

        uris.remove(0);

        uris
    }

    /// Every file with the files that it imports or injects.
    pub(crate) fn import_edges(self) -> Vec<(Uri, Vec<Uri>)> {
        self.graph_uris()
            .into_iter()
            .map(|origin| {
                let targets = self
                    .imports_of(&origin)
                    .into_iter()
                    .map(|(_, target)| target)
                    .collect();

                (origin, targets)
            })
            .collect()
    }

    /// The files in memory whose imports, direct and indirect, all lead to other files in memory.
    #[must_use]
    pub fn find_loaded_files(&self) -> FxHashSet<SourceFile> {
        let db = self.workspace.db();
        let mut files: FxHashSet<SourceFile> = self
            .workspace
            .files()
            .filter(|file| file.text(db).is_some())
            .collect();
        let mut importers: FxHashMap<SourceFile, Vec<SourceFile>> = FxHashMap::default();
        let mut unloaded_files = Vec::new();

        for &file in &files {
            let links = file.links(db);

            for import in file.imports(db) {
                match links.get(&import.target) {
                    Some(target) if files.contains(target) => {
                        importers.entry(*target).or_default().push(file);
                    }
                    _ => unloaded_files.push(file),
                }
            }
        }

        while let Some(file) = unloaded_files.pop() {
            if files.remove(&file) {
                unloaded_files.extend(importers.get(&file).into_iter().flatten());
            }
        }

        files
    }

    /// Adds `root` and everything that it imports.
    pub fn extend_with_imports(&self, files: &mut FxHashSet<SourceFile>, root: &Uri) {
        let db = self.workspace.db();
        let mut stack: Vec<SourceFile> = self.workspace.file(root).into_iter().collect();

        while let Some(file) = stack.pop() {
            if files.insert(file) {
                stack.extend(file.resolved_imports(db).iter().map(|&(_, target)| target));
            }
        }
    }

    #[must_use]
    pub fn import_component(&self, uri: &Uri) -> Vec<Uri> {
        let mut neighbours: FxHashMap<Uri, Vec<Uri>> = FxHashMap::default();

        for origin in self.graph_uris() {
            for (_, target) in self.imports_of(&origin) {
                neighbours
                    .entry(target.clone())
                    .or_default()
                    .push(origin.clone());
                neighbours.entry(origin.clone()).or_default().push(target);
            }
        }

        let mut component = vec![uri.clone()];
        let mut members: FxHashSet<Uri> = FxHashSet::from_iter([uri.clone()]);
        let mut next = 0;

        while let Some(current) = component.get(next).cloned() {
            next += 1;

            for neighbour in neighbours.get(&current).into_iter().flatten() {
                if members.insert(neighbour.clone()) {
                    component.push(neighbour.clone());
                }
            }
        }

        component
    }

    /// All files that analysis of `roots` reads, including dependencies and injected files.
    #[must_use]
    pub fn import_closure(&self, roots: &[Uri]) -> FxHashSet<Uri> {
        let mut files: FxHashSet<Uri> = roots.iter().cloned().collect();
        let mut queue: Vec<Uri> = roots.to_vec();
        let mut expansion_set: FxHashSet<Uri> = FxHashSet::default();

        while let Some(current) = queue.pop() {
            if !expansion_set.insert(current.clone()) {
                continue;
            }

            for (kind, target) in self.imports_of(&current) {
                files.insert(target.clone());

                if kind.is_dependency() {
                    queue.push(target);
                }
            }
        }

        files
    }
}
