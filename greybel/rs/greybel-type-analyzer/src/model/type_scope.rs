use std::borrow::Cow;

use greybel_core::Span;
use greybel_documents::Uri;

use super::{DocumentIndex, MapId, TypeNameId};
use crate::layer::{LayeredMap, LayeredVec};
use crate::types::TypeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeNameKind {
    /// A `type` statement with members, `@type` or `@vtype`.
    Custom,
    /// `type Name = Type` or `@typedef`.
    Alias,
    Enum,
    Class,
}

impl TypeNameKind {
    const fn rank(self) -> u8 {
        match self {
            Self::Alias => 0,
            Self::Custom => 1,
            Self::Enum => 2,
            Self::Class => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeName {
    pub name: String,
    pub kind: TypeNameKind,
    pub document: DocumentIndex,
    pub span: Span,
    pub map: Option<MapId>,
    pub ty: Option<TypeId>,
}

/// Type-name visibility between documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeReach {
    /// Its own names and those of the files it shares code or types with through `#include`, `#include_once` and
    /// `#include type`.
    Include,
    /// Names that reach it only through `#import` or `import_code`; an included name of the same spelling takes
    /// precedence.
    Import,
}

/// Type declarations and their visibility through includes and imports.
/// User files cannot see Greybel's internal library module names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypeScope {
    names: LayeredVec<TypeName>,
    ids: LayeredMap<String, Vec<TypeNameId>>,
    reach: LayeredVec<Vec<Option<TypeReach>>>,
    uris: LayeredVec<Uri>,
}

impl TypeScope {
    pub(crate) fn set_documents(&mut self, uris: Vec<Uri>, reach: Vec<Vec<Option<TypeReach>>>) {
        self.uris = uris.into_iter().collect();
        self.reach = reach.into_iter().collect();
    }

    /// Adds documents that no earlier one can see.
    pub(crate) fn add_documents(&mut self, uris: Vec<Uri>, reach: Vec<Vec<Option<TypeReach>>>) {
        for uri in uris {
            self.uris.push(uri);
        }

        for row in reach {
            self.reach.push(row);
        }
    }

    /// Makes later copies cheap.
    pub(crate) fn share(&mut self) {
        self.names.share();
        self.ids.share();
        self.reach.share();
        self.uris.share();
    }

    pub(crate) fn insert(&mut self, name: TypeName) -> TypeNameId {
        let id = TypeNameId::new(self.names.len());

        self.ids.get_or_default(name.name.clone()).push(id);
        self.names.push(name);

        id
    }

    #[must_use]
    pub fn get(&self, id: TypeNameId) -> &TypeName {
        &self.names[id.index()]
    }

    pub(crate) fn get_mut(&mut self, id: TypeNameId) -> &mut TypeName {
        &mut self.names[id.index()]
    }

    pub fn iter(&self) -> impl Iterator<Item = (TypeNameId, &TypeName)> {
        self.names
            .iter()
            .enumerate()
            .map(|(index, name)| (TypeNameId::new(index), name))
    }

    #[must_use]
    pub fn reach(&self, viewer: DocumentIndex, document: DocumentIndex) -> Option<TypeReach> {
        if viewer == document {
            return Some(TypeReach::Include);
        }

        self.reach
            .get(viewer as usize)
            .and_then(|row| row.get(document as usize))
            .copied()
            .flatten()
    }

    #[must_use]
    pub fn is_visible(&self, viewer: DocumentIndex, document: DocumentIndex) -> bool {
        self.reach(viewer, document).is_some()
    }

    pub fn visible(
        &self,
        viewer: DocumentIndex,
        name: &str,
    ) -> impl Iterator<Item = TypeNameId> + '_ {
        self.ids
            .get(name)
            .into_iter()
            .flatten()
            .copied()
            .filter(move |&id| self.is_visible(viewer, self.get(id).document))
    }

    /// Own and include declarations take precedence over imports, then aliases over custom types,
    /// enums, and classes.
    #[must_use]
    pub fn find(&self, viewer: DocumentIndex, name: &str) -> Option<TypeNameId> {
        self.visible(viewer, name).min_by_key(|&id| {
            let declaration = self.get(id);

            (
                self.reach(viewer, declaration.document) != Some(TypeReach::Include),
                declaration.document != viewer,
                declaration.kind.rank(),
                declaration.document,
            )
        })
    }

    pub fn declarations(&self, name: &str) -> impl Iterator<Item = TypeNameId> + '_ {
        self.ids.get(name).into_iter().flatten().copied()
    }

    /// Qualifies a duplicate name from another document with its module label.
    #[must_use]
    pub fn display_name(&self, viewer: DocumentIndex, id: TypeNameId) -> Cow<'_, str> {
        let declaration = self.get(id);
        let has_duplicate = self
            .visible(viewer, &declaration.name)
            .any(|other| other != id);

        if declaration.document == viewer || !has_duplicate {
            Cow::Borrowed(&declaration.name)
        } else {
            Cow::Owned(self.qualified_name(viewer, id))
        }
    }

    #[must_use]
    pub fn qualified_name(&self, viewer: DocumentIndex, id: TypeNameId) -> String {
        let declaration = self.get(id);

        match (
            self.uris.get(viewer as usize),
            self.uris.get(declaration.document as usize),
        ) {
            (Some(viewer), Some(document)) => format!(
                "{} ({})",
                declaration.name,
                relative_label(viewer, document)
            ),
            _ => declaration.name.clone(),
        }
    }

    #[must_use]
    pub fn custom_declaration(&self, name: &str, map: MapId) -> Option<TypeNameId> {
        self.declarations(name)
            .find(|&id| self.get(id).map == Some(map))
    }

    pub(crate) fn find_kind(
        &self,
        viewer: DocumentIndex,
        name: &str,
        kind: TypeNameKind,
    ) -> Option<TypeNameId> {
        self.find(viewer, name)
            .filter(|&id| self.get(id).kind == kind)
    }

    /// Unique names visible to `viewer`.
    pub fn visible_names(&self, viewer: DocumentIndex) -> impl Iterator<Item = &str> + '_ {
        self.ids
            .iter()
            .filter(move |(name, _)| self.visible(viewer, name).next().is_some())
            .map(|(name, _)| name.as_str())
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = (&str, &[TypeNameId])> {
        self.ids
            .iter()
            .map(|(name, ids)| (name.as_str(), ids.as_slice()))
    }
}

/// Uses an import-style relative path, or `target`'s label across file systems.
fn relative_label(file: &Uri, target: &Uri) -> String {
    let is_path =
        |uri: &Uri| matches!(uri.scheme(), Uri::FILE | Uri::MEMORY) && uri.authority().is_empty();

    if !is_path(file) || file.scheme() != target.scheme() {
        return target.label();
    }

    let (file_path, target_path) = (file.comparable_path(), target.comparable_path());
    let folder: Vec<&str> = match file_path.rsplit_once('/') {
        Some((folder, _)) => folder.split('/').collect(),
        None => Vec::new(),
    };
    let target_segments: Vec<&str> = target_path.split('/').collect();
    let common = folder
        .iter()
        .zip(&target_segments[..target_segments.len() - 1])
        .take_while(|(left, right)| left == right)
        .count();
    let mut segments: Vec<&str> = vec![".."; folder.len() - common];

    segments.extend(target.path().split('/').skip(common));

    segments.join("/")
}
