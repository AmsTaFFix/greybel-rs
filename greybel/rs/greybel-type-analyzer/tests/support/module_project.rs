use std::collections::BTreeMap;

use greybel_core::{ColumnSettings, LineIndex, Position};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Analyzer, Database, Dialect, EditRefusal, Workspace, WorkspaceEdit};

use super::workspace::load;
use super::{parse_markers, uri};

pub const BELL: &str = "/lib/bell.src";
pub const GONG: &str = "/sound/gong.src";

pub const GONG_SOURCE: &str = "Gong = {}\n\nmodule.exports = Gong\n";

/// Files of modules, one with the marker of the member to edit.
pub struct ModuleProject {
    files: BTreeMap<String, String>,
    path: String,
    position: Position,
}

impl ModuleProject {
    pub fn new(files: &[(&str, &str)]) -> Self {
        let mut place = None;
        let files = files
            .iter()
            .map(|&(path, source)| {
                let (text, positions) = parse_markers(source);

                if let Some(&position) = positions.first() {
                    place = Some((path.to_owned(), position));
                }

                (path.to_owned(), text)
            })
            .collect();
        let (path, position) = place.expect("a marker");

        Self {
            files,
            path,
            position,
        }
    }

    fn workspace(&self) -> Workspace<Database> {
        let provider = MemoryProvider::from_iter(
            self.files
                .iter()
                .map(|(path, text)| (path.as_str(), text.as_str())),
        );
        let paths: Vec<&str> = self.files.keys().map(String::as_str).collect();

        load(Dialect::Greybel, &provider, &paths)
    }

    fn edit_to(&self, target: &str) -> Result<WorkspaceEdit, EditRefusal> {
        Analyzer::new(&self.workspace()).move_member(&uri(&self.path), self.position, &uri(target))
    }

    fn edit_inline(&self) -> Result<WorkspaceEdit, EditRefusal> {
        Analyzer::new(&self.workspace()).inline_function(&uri(&self.path), self.position)
    }

    /// The files that moving the member to `gong.src` changes, with their new text.
    pub fn moved(&self) -> BTreeMap<&str, String> {
        self.apply(self.edit_to(GONG))
    }

    /// The files that inlining the function changes, with their new text.
    pub fn inlined(&self) -> BTreeMap<&str, String> {
        self.apply(self.edit_inline())
    }

    pub fn inline_refusal(&self) -> String {
        self.edit_inline().expect_err("a refusal").to_string()
    }

    fn apply(&self, edit: Result<WorkspaceEdit, EditRefusal>) -> BTreeMap<&str, String> {
        let edit = edit.unwrap_or_else(|refusal| panic!("{refusal}"));

        self.files
            .iter()
            .filter_map(|(path, text)| {
                let edits = edit.changes.get(&uri(path))?;
                let lines = LineIndex::new(text);
                let offset = |position| {
                    lines
                        .offset(position, ColumnSettings::default())
                        .expect("a position in the file") as usize
                };
                let mut text = text.clone();

                for edit in edits.iter().rev() {
                    let range = offset(edit.range.start)..offset(edit.range.end);

                    text.replace_range(range, &edit.new_text);
                }

                Some((path.as_str(), text))
            })
            .filter(|(path, text)| self.files[*path] != *text)
            .collect()
    }

    pub fn refusal(&self) -> String {
        self.refusal_to(GONG)
    }

    pub fn refusal_to(&self, target: &str) -> String {
        format!(
            "Can't move: {}",
            self.edit_to(target).expect_err("a refusal")
        )
    }
}
