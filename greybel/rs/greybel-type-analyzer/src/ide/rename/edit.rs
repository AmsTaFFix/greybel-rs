use std::collections::BTreeMap;

use greybel_core::Range;
use greybel_documents::Uri;

use super::NameConflict;
use crate::ide::{BuiltinUse, GroupMember, Location};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TextEdit {
    pub range: Range,
    pub new_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkspaceEdit {
    pub changes: BTreeMap<Uri, Vec<TextEdit>>,
    /// Member-name edits on receivers of unknown type that require user confirmation.
    pub possible_changes: BTreeMap<Uri, Vec<TextEdit>>,
    /// Edits of member names passed in a call with their map, which require user confirmation.
    pub passed_name_changes: BTreeMap<Uri, Vec<TextEdit>>,
    pub group: Vec<GroupMember>,
    pub builtin_uses: Vec<BuiltinUse>,
    /// Applying the edit would merge the symbol with this one.
    pub name_conflict: Option<NameConflict>,
}

impl WorkspaceEdit {
    pub(crate) fn from_file(uri: &Uri, edits: Vec<TextEdit>) -> Self {
        let mut edit = Self::default();

        edit.changes.insert(uri.clone(), edits);

        edit
    }

    pub fn include_possible_changes(&mut self, select: impl Fn(&Uri, &TextEdit) -> bool) {
        for (uri, edits) in self
            .possible_changes
            .iter_mut()
            .chain(&mut self.passed_name_changes)
        {
            let (selection, remainder) = std::mem::take(edits)
                .into_iter()
                .partition(|edit| select(uri, edit));

            *edits = remainder;
            self.changes
                .entry(uri.clone())
                .or_default()
                .extend::<Vec<TextEdit>>(selection);
        }

        self.changes.retain(|_, edits| !edits.is_empty());
        self.possible_changes.retain(|_, edits| !edits.is_empty());
        self.passed_name_changes
            .retain(|_, edits| !edits.is_empty());
    }

    #[must_use]
    pub fn extract_files(&mut self, select: impl Fn(&Uri) -> bool) -> Self {
        Self {
            changes: Self::extract(&mut self.changes, &select),
            possible_changes: Self::extract(&mut self.possible_changes, &select),
            passed_name_changes: Self::extract(&mut self.passed_name_changes, &select),
            group: Vec::new(),
            builtin_uses: Vec::new(),
            name_conflict: None,
        }
    }

    fn extract(
        changes: &mut BTreeMap<Uri, Vec<TextEdit>>,
        select: &impl Fn(&Uri) -> bool,
    ) -> BTreeMap<Uri, Vec<TextEdit>> {
        let (selection, remainder) = std::mem::take(changes)
            .into_iter()
            .partition(|(uri, _)| select(uri));

        *changes = remainder;

        selection
    }

    pub(crate) fn add(&mut self, location: Location, text: String) {
        Self::insert(&mut self.changes, location, text);
    }

    pub(crate) fn add_possible(&mut self, location: Location, text: String) {
        Self::insert(&mut self.possible_changes, location, text);
    }

    pub(crate) fn add_passed_name(&mut self, location: Location, text: String) {
        Self::insert(&mut self.passed_name_changes, location, text);
    }

    fn insert(changes: &mut BTreeMap<Uri, Vec<TextEdit>>, location: Location, text: String) {
        changes.entry(location.uri).or_default().push(TextEdit {
            range: location.range,
            new_text: text,
        });
    }
}
