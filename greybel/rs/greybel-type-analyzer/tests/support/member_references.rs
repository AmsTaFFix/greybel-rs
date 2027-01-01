use greybel_core::Position;
use greybel_type_analyzer::{Analyzer, Database, Location, Workspace};

use super::import_references::places;
use super::type_scope::load_files;
use super::uri;

pub const SAVE_SLOTS: &str = "export SaveSlots = {}
SaveSlots.create = function(folder)
  slots = new SaveSlots
  slots.folder = folder
  return slots
end function
SaveSlots.|remove = function(slot)
  return \"removed \" + slot
end function";

pub const LAUNCHER: &str = "#import save_slots from \"save_slots.src\"
export Launcher = {}
Launcher.create = function(slots)
  launcher = new Launcher
  launcher.slots = slots
  return launcher
end function
Launcher.remove_slot = function(slot)
  return self.slots.remove(slot)
end function";

pub const MAIN: &str = "#import save_slots from \"save_slots.src\"
#import launcher from \"launcher.src\"
slots = save_slots.SaveSlots.create(\"saves\")
window = launcher.Launcher.create(slots)
print window.remove_slot(1)";

pub const TOOL: &str = "Tool = {}
Tool.|run = function()
  return 1
end function";

pub const TOOL_REPLACEMENT: &str = "#include_once \"tool.src\"
Tool = {}
Tool.run = function()
  return \"text\"
end function
#include_once \"part.src\"";

pub type PlaceTable = Vec<(String, u32, u32)>;

pub struct MemberProject {
    pub workspace: Workspace<Database>,
    pub target: (String, Position),
}

impl MemberProject {
    pub fn load(files: &[(&str, &str)]) -> Self {
        let (workspace, positions) = load_files(files);

        Self {
            workspace,
            target: positions.into_iter().next().expect("a marked target"),
        }
    }

    pub fn references(&self) -> Vec<(String, u32, u32)> {
        self.places(|analyzer, path, position| analyzer.references(&uri(path), position))
    }

    pub fn possible_references(&self) -> Vec<(String, u32, u32)> {
        self.places(|analyzer, path, position| analyzer.possible_references(&uri(path), position))
    }

    pub fn passed_names(&self) -> Vec<(String, u32, u32)> {
        self.places(|analyzer, path, position| analyzer.passed_names(&uri(path), position))
    }

    pub fn rename(&self, name: &str) -> (PlaceTable, PlaceTable) {
        let (path, position) = &self.target;
        let edit = Analyzer::new(&self.workspace)
            .rename(&uri(path), *position, name)
            .expect("renameable");
        let places_of =
            |changes: &std::collections::BTreeMap<_, Vec<greybel_type_analyzer::TextEdit>>| {
                places(
                    changes
                        .iter()
                        .flat_map(|(uri, edits)| {
                            edits.iter().map(|edit| Location {
                                uri: Clone::clone(uri),
                                range: edit.range,
                            })
                        })
                        .collect(),
                )
            };

        (places_of(&edit.changes), places_of(&edit.possible_changes))
    }

    fn places(
        &self,
        find: impl Fn(&Analyzer<'_>, &str, Position) -> Vec<Location>,
    ) -> Vec<(String, u32, u32)> {
        let (path, position) = &self.target;

        places(find(&Analyzer::new(&self.workspace), path, *position))
    }
}

pub fn member_places<const N: usize>(places: [(&str, u32, u32); N]) -> Vec<(String, u32, u32)> {
    places
        .iter()
        .map(|&(path, line, character)| (path.to_owned(), line, character))
        .collect()
}
