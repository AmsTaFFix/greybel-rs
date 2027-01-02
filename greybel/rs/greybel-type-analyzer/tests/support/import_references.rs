use greybel_core::Position;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{
    Analyzer, Database, Dialect, Location, NameConflict, Workspace, WorkspaceEdit,
};

use super::type_scope::load_files;
use super::uri;
use super::workspace::{load, message_texts};

pub struct ImportProject {
    pub workspace: Workspace<Database>,
    pub positions: Vec<(String, Position)>,
}

impl ImportProject {
    pub fn at(&self, index: usize) -> (&str, Position) {
        let (path, position) = &self.positions[index];

        (path, *position)
    }

    pub fn references(&self, index: usize) -> Vec<(String, u32, u32)> {
        let (path, position) = self.at(index);

        places(Analyzer::new(&self.workspace).references(&uri(path), position))
    }

    pub fn rename(&self, index: usize, name: &str) -> Vec<(String, u32, u32, String)> {
        let (path, position) = self.at(index);
        let edit = Analyzer::new(&self.workspace)
            .rename(&uri(path), position, name)
            .expect("renameable");
        let mut edits: Vec<(String, u32, u32, String)> = edit
            .changes
            .iter()
            .flat_map(|(uri, edits)| {
                edits.iter().map(move |edit| {
                    (
                        uri.path().to_owned(),
                        edit.range.start.line,
                        edit.range.start.character,
                        edit.new_text.clone(),
                    )
                })
            })
            .collect();

        edits.sort();

        edits
    }
}

pub fn places(locations: Vec<Location>) -> Vec<(String, u32, u32)> {
    let mut places: Vec<(String, u32, u32)> = locations
        .into_iter()
        .map(|location| {
            (
                location.uri.path().to_owned(),
                location.range.start.line,
                location.range.start.character,
            )
        })
        .collect();

    places.sort();
    places.dedup();

    places
}

/// `|` marks, in order: the class, function and value declarations in `/lib/level.src`; the class import, use
/// and annotation in `/world.src`; the class alias, the aliased value import, the alias use and the function use
/// in `/hero.src`; the import from `/barrel.src` and its use in `/main.src`.
pub fn with_import_bindings() -> ImportProject {
    let (workspace, positions) = load_files(&[
        (
            "/lib/level.src",
            "export class |Level\n  constructor(name)\n    self.name = name\n  end function\nend class\nexport |make = function(name)\n  return Level.create(name)\nend function\nexport |SIZE = 3",
        ),
        (
            "/world.src",
            "#import {|Level} from \"lib/level.src\"\nw = |Level.create(\"a\")\nexport name = function(level: |Level)\n  return level.name\nend function",
        ),
        (
            "/hero.src",
            "#import {Level as |Zone, make, |SIZE as size} from \"lib/level.src\"\nh = |Zone.create(\"b\")\nexport m = |make(size)",
        ),
        (
            "/barrel.src",
            "#import {Level} from \"lib/level.src\"\nexport Level = Level",
        ),
        (
            "/main.src",
            "#import {|Level} from \"barrel.src\"\n#import world from \"world.src\"\n#import hero from \"hero.src\"\nz = |Level.create(\"c\")",
        ),
    ]);

    ImportProject {
        workspace,
        positions,
    }
}

pub const LEVEL_FILES: [(&str, &str); 4] = [
    (
        "/src/lib/level.src",
        "// A level.\nexport class Level\n  constructor(width)\n    self.width = width\n  end function\nend class",
    ),
    (
        "/src/lib/hero.src",
        "#import {Level} from \"level.src\"\nexport step = function(level: Level)\n  return level.width\nend function",
    ),
    (
        "/tests/probe.src",
        "#import {Level} from \"../src/lib/level.src\"\nprint Level.create(1).width",
    ),
    (
        "/src/main.src",
        "#import {Level} from \"lib/level.src\"\n#import {step} from \"lib/hero.src\"\nlevel = Level.create(3)\nprint step(level)",
    ),
];

pub fn load_level_files(files: &[(String, String)]) -> Workspace<Database> {
    let provider: MemoryProvider = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();

    load(
        Dialect::Greybel,
        &provider,
        &["/src/main.src", "/tests/probe.src"],
    )
}

pub fn level_files() -> Vec<(String, String)> {
    LEVEL_FILES
        .iter()
        .map(|&(path, text)| (path.to_owned(), text.to_owned()))
        .collect()
}

pub fn apply(files: &[(String, String)], edit: &WorkspaceEdit) -> Vec<(String, String)> {
    files
        .iter()
        .map(|(path, text)| {
            let mut text = text.clone();
            let mut edits = edit.changes.get(&uri(path)).cloned().unwrap_or_default();

            edits.sort_by_key(|edit| std::cmp::Reverse(edit.range.start));

            for edit in edits {
                let range = offset(&text, edit.range.start)..offset(&text, edit.range.end);

                text.replace_range(range, &edit.new_text);
            }

            (path.clone(), text)
        })
        .collect()
}

/// `position` is one-based, in an ASCII text.
fn offset(text: &str, position: Position) -> usize {
    let line_start: usize = text
        .split_inclusive('\n')
        .take(position.line as usize - 1)
        .map(str::len)
        .sum();

    line_start + position.character as usize - 1
}

pub fn diagnostics(workspace: &Workspace<Database>, files: &[(String, String)]) -> Vec<String> {
    files
        .iter()
        .flat_map(|(path, _)| {
            message_texts(workspace, path)
                .into_iter()
                .map(move |message| format!("{path}: {message}"))
        })
        .collect()
}

/// `|` marks the symbol to rename. A conflict is `line:character` of its definition, or `built-in`.
pub fn rename_conflict(source: &str, name: &str) -> Option<String> {
    let (workspace, positions) = load_files(&[("/main.src", source)]);
    let edit = Analyzer::new(&workspace)
        .rename(&uri("/main.src"), positions[0].1, name)
        .expect("renameable");

    edit.name_conflict.map(|conflict| match conflict {
        NameConflict::Builtin => "built-in".to_owned(),
        NameConflict::Definition(location) => {
            let start = location.range.start;

            format!("{}:{}", start.line, start.character)
        }
    })
}
