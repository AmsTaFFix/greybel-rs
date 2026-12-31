use greybel_core::Position;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{
    Analyzer, CompletionItemKind, Database, Dialect, Location, Workspace, WorkspaceEdit,
};

use super::workspace::load;
use super::{PATH, parse_markers, uri, with_document};

pub fn completions(
    workspace: &Workspace<Database>,
    position: Position,
) -> Vec<(String, CompletionItemKind, String)> {
    Analyzer::new(workspace)
        .completions(&uri(PATH), position)
        .into_iter()
        .map(|item| (item.label, item.kind, item.detail))
        .collect()
}

pub fn completion_labels(
    workspace: &Workspace<Database>,
    path: &str,
    position: Position,
) -> Vec<String> {
    Analyzer::new(workspace)
        .completions(&uri(path), position)
        .into_iter()
        .map(|item| item.label)
        .collect()
}

pub fn find(
    items: &[(String, CompletionItemKind, String)],
    name: &str,
) -> Option<(CompletionItemKind, String)> {
    items
        .iter()
        .find(|(label, ..)| label == name)
        .map(|(_, kind, detail)| (*kind, detail.clone()))
}

pub fn starts(locations: Vec<Location>) -> Vec<(u32, u32)> {
    locations
        .into_iter()
        .map(|location| (location.range.start.line, location.range.start.character))
        .collect()
}

pub fn edited_places(edit: &WorkspaceEdit) -> Vec<(&str, u32, u32)> {
    edit.changes
        .iter()
        .flat_map(|(path, edits)| {
            edits.iter().map(move |edit| {
                (
                    path.path(),
                    edit.range.start.line,
                    edit.range.start.character,
                )
            })
        })
        .collect()
}

pub fn definition_lines(workspace: &Workspace<Database>, at: Position) -> Vec<u32> {
    Analyzer::new(workspace)
        .definition(&uri(PATH), at)
        .into_iter()
        .map(|location| location.range.start.line)
        .collect()
}

pub fn with_definitions_and_references() -> (Workspace<Database>, Vec<Position>) {
    let (source, at) = parse_markers(
        "|count = 1
        |count = count + 1
        f = function(|value)
          return |value + |count
        end function
        Thing = {}
        Thing.|name = \"a\"
        print Thing.|name",
    );

    (with_document(Dialect::MiniScript, &source), at)
}

pub struct RenameProject {
    pub workspace: Workspace<Database>,
    pub main: Vec<Position>,
    pub lib: Vec<Position>,
}

pub fn rename_project() -> RenameProject {
    let (lib, lib_positions) = parse_markers(
        "helper = function(value)\n  return value\nend function\nobj = {}\nobj.|count = 1\n",
    );
    let (main, positions) =
        parse_markers("#include \"lib.src\"\nx = |helper(obj.count)\nhelper = 2\n");
    let provider = MemoryProvider::from_iter([("/lib.src", lib.as_str()), (PATH, main.as_str())]);

    RenameProject {
        workspace: load(Dialect::Greybel, &provider, &[PATH]),
        main: positions,
        lib: lib_positions,
    }
}

pub fn with_native_and_keyword() -> (Workspace<Database>, Vec<Position>) {
    let (source, positions) = parse_markers("x = |print\n|if true then\nend if");

    (with_document(Dialect::MiniScript, &source), positions)
}

pub fn with_scoped_definitions() -> (Workspace<Database>, Vec<Position>) {
    let (source, at) = parse_markers(
        "tri = \"12345\"
        bar = function
          tri = 123
          foo = function
            tri = false
            foo = function
              tri = []
              print |tri
            end function
          end function
        end function
        obj = {}
        obj.test = 123
        test = function
          print obj.|test
        end function
        literal = { \"abc\": \"def\" }
        print literal.|abc
        indexed = {}
        indexed[\"abc\"] = 1
        print indexed.|abc",
    );

    (with_document(Dialect::MiniScript, &source), at)
}

pub fn with_members_after_dot() -> (Workspace<Database>, Vec<Position>) {
    let (source, at) = parse_markers(
        "Animal = {\"name\": \"cat\"}
        Animal.speak = function
          return \"meow\"
        end function
        Dog = new Animal
        Dog.|
        print get_shell.|",
    );

    (with_document(Dialect::GreyScript, &source), at)
}

pub fn with_in_scope_and_unknown_members() -> (Workspace<Database>, Vec<Position>) {
    let (source, at) = parse_markers(
        "map.test = function
          foo = \"test\"
        end function
        bar = 123
        |
        unknownValue = get_custom_object.anything
        unknownValue.|",
    );

    (with_document(Dialect::GreyScript, &source), at)
}
