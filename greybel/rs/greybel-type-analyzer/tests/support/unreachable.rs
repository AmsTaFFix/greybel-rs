use std::collections::BTreeMap;

use greybel_core::Position;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Analyzer, Database, Dialect, TextEdit, Uri, Workspace};

use super::import_references::places;
use super::{parse_markers, uri};

pub const MAIN: &str = "class Character
\tconstructor(name)
\t\tself.name = name
\t\tself.gear = {\"weapon\": \"sword\"}
\t\treturn self
\tend function

\t|equipped(kind)
\t\treturn self.gear[kind]
\tend function
end class

describe = function(who)
\treturn who.name + \" holds a \" + who.equipped(\"weapon\")
end function

print describe(Character.create(\"Ada\"))";

pub const POTION: &str = "export coat = function(owner)
\tweapon = owner.equipped(\"weapon\")
\treturn \"You coat the \" + weapon + \".\"
end function

export weapon = function(holder)
\treturn holder.equipped(\"weapon\")
end function";

pub const HELPERS: &str = "weapon = function(holder)
\treturn holder.equipped(\"weapon\")
end function";

pub const MAIN_WITH_IMPORT: &str = "#import potion from \"potion.src\"
class Character
\tconstructor(name)
\t\tself.name = name
\t\tself.gear = {\"weapon\": \"sword\"}
\t\treturn self
\tend function

\t|equipped(kind)
\t\treturn self.gear[kind]
\tend function
end class

describe = function(who)
\treturn who.name + \" holds a \" + who.equipped(\"weapon\")
end function

print describe(Character.create(\"Ada\"))
print potion.weapon(Character.create(\"Bo\"))";

pub const GEAR: &str = "#import {Character} from \"character.src\"
// @param {Character} owner
export weapon = function(owner)
  return owner.equipped(\"weapon\")
end function
export new_character_weapon = function
  return Character.create(\"Cy\").equipped(\"weapon\")
end function";

pub const CHARACTER: &str = "export class Character
  constructor(name)
    self.name = name
    return self
  end function
  |equipped(kind)
    return kind
  end function
end class";

pub const CHARACTER_MAIN: &str = "#import {Character} from \"character.src\"
print Character.create(\"Ada\").equipped(\"weapon\")";

pub type PlaceList = Vec<(String, u32, u32)>;

pub struct ProjectWorkspace {
    pub workspace: Workspace<Database>,
    pub positions: Vec<(String, Position)>,
}

impl ProjectWorkspace {
    pub fn load(files: &[(&str, &str)]) -> Self {
        let mut positions = Vec::new();
        let texts: Vec<(String, String)> = files
            .iter()
            .map(|&(path, source)| {
                let (text, marks) = parse_markers(source);

                positions.extend(marks.into_iter().map(|mark| (path.to_owned(), mark)));

                (path.to_owned(), text)
            })
            .collect();
        let provider: MemoryProvider = texts
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        let mut workspace = super::new_workspace(Dialect::Greybel);

        for (path, _) in &texts {
            workspace.load(&uri(path), &provider).expect("loads");
        }

        Self {
            workspace,
            positions,
        }
    }

    pub fn references(&self, index: usize) -> PlaceList {
        let (path, position) = &self.positions[index];

        places(Analyzer::new(&self.workspace).references(&uri(path), *position))
    }

    pub fn possible_references(&self, index: usize) -> PlaceList {
        let (path, position) = &self.positions[index];

        places(Analyzer::new(&self.workspace).possible_references(&uri(path), *position))
    }

    pub fn rename(&self, index: usize, name: &str) -> (PlaceList, PlaceList) {
        let (path, position) = &self.positions[index];
        let edit = Analyzer::new(&self.workspace)
            .rename(&uri(path), *position, name)
            .expect("renameable");

        (
            Self::edit_places(&edit.changes),
            Self::edit_places(&edit.possible_changes),
        )
    }

    fn edit_places(changes: &BTreeMap<Uri, Vec<TextEdit>>) -> PlaceList {
        let mut places: PlaceList = changes
            .iter()
            .flat_map(|(uri, edits)| {
                edits.iter().map(|edit| {
                    (
                        uri.path().to_owned(),
                        edit.range.start.line,
                        edit.range.start.character,
                    )
                })
            })
            .collect();

        places.sort();

        places
    }
}
