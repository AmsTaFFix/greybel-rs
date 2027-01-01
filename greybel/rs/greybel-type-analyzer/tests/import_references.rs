use greybel_core::Position;
use greybel_type_analyzer::Analyzer;

use crate::support::import_references::{
    apply, diagnostics, level_files, load_level_files, places, rename_conflict,
    with_import_bindings,
};
use crate::support::uri;

const CLASS_REFERENCES: [(&str, u32, u32); 13] = [
    ("/barrel.src", 1, 10),
    ("/barrel.src", 2, 8),
    ("/barrel.src", 2, 16),
    ("/hero.src", 1, 10),
    ("/hero.src", 1, 19),
    ("/hero.src", 2, 5),
    ("/lib/level.src", 1, 14),
    ("/lib/level.src", 7, 10),
    ("/main.src", 1, 10),
    ("/main.src", 4, 5),
    ("/world.src", 1, 10),
    ("/world.src", 2, 5),
    ("/world.src", 3, 31),
];

fn places_of<const N: usize>(places: [(&str, u32, u32); N]) -> Vec<(String, u32, u32)> {
    places
        .iter()
        .map(|&(path, line, character)| (path.to_owned(), line, character))
        .collect()
}

fn edits<const N: usize>(edits: [(&str, u32, u32, &str); N]) -> Vec<(String, u32, u32, String)> {
    edits
        .iter()
        .map(|&(path, line, character, text)| (path.to_owned(), line, character, text.to_owned()))
        .collect()
}

#[test]
fn should_find_the_references_of_an_exported_class_from_any_import_use_or_annotation() {
    let project = with_import_bindings();

    for index in [0, 3, 4, 5, 6, 8, 10, 11] {
        assert_eq!(
            project.references(index),
            places_of(CLASS_REFERENCES),
            "from {:?}",
            project.at(index)
        );
    }
}

#[test]
fn should_find_the_references_of_an_exported_function_and_value_through_named_imports() {
    let project = with_import_bindings();
    let function = places_of([
        ("/hero.src", 1, 25),
        ("/hero.src", 3, 12),
        ("/lib/level.src", 6, 8),
    ]);
    let value = places_of([
        ("/hero.src", 1, 31),
        ("/hero.src", 1, 39),
        ("/hero.src", 3, 17),
        ("/lib/level.src", 9, 8),
    ]);

    assert_eq!(
        [1, 9, 2, 7].map(|index| project.references(index)),
        [function.clone(), function, value.clone(), value]
    );
}

#[test]
fn should_rename_an_exported_class_with_its_imports_uses_and_annotations() {
    let project = with_import_bindings();
    let everywhere = edits([
        ("/barrel.src", 1, 10, "Zone"),
        ("/barrel.src", 2, 8, "Zone"),
        ("/barrel.src", 2, 16, "Zone"),
        ("/hero.src", 1, 10, "Zone"),
        ("/lib/level.src", 1, 14, "Zone"),
        ("/lib/level.src", 7, 10, "Zone"),
        ("/main.src", 1, 10, "Zone"),
        ("/main.src", 4, 5, "Zone"),
        ("/world.src", 1, 10, "Zone"),
        ("/world.src", 2, 5, "Zone"),
        ("/world.src", 3, 31, "Zone"),
    ]);

    assert_eq!(project.rename(0, "Zone"), everywhere);
    assert_eq!(project.rename(5, "Zone"), everywhere);
}

#[test]
fn should_rename_an_exported_function_and_value_with_the_imported_name_only_of_an_alias() {
    let project = with_import_bindings();

    assert_eq!(
        project.rename(1, "build"),
        edits([
            ("/hero.src", 1, 25, "build"),
            ("/hero.src", 3, 12, "build"),
            ("/lib/level.src", 6, 8, "build"),
        ])
    );
    assert_eq!(
        project.rename(2, "COUNT"),
        edits([
            ("/hero.src", 1, 31, "COUNT"),
            ("/lib/level.src", 9, 8, "COUNT")
        ])
    );
    assert_eq!(project.rename(7, "COUNT"), project.rename(2, "COUNT"));
}

#[test]
fn should_rename_only_the_local_name_from_an_import_or_a_use() {
    let project = with_import_bindings();
    let world = edits([
        ("/world.src", 1, 10, "Level as Zone"),
        ("/world.src", 2, 5, "Zone"),
    ]);

    assert_eq!(project.rename(3, "Zone"), world);
    assert_eq!(project.rename(4, "Zone"), world);
    assert_eq!(
        project.rename(8, "Stage"),
        edits([("/hero.src", 1, 19, "Stage"), ("/hero.src", 2, 5, "Stage")])
    );
    assert_eq!(
        project.rename(9, "build"),
        edits([
            ("/hero.src", 1, 25, "make as build"),
            ("/hero.src", 3, 12, "build")
        ])
    );
}

#[test]
fn should_keep_every_importing_file_valid_after_renaming_an_exported_class() {
    let files = level_files();
    let workspace = load_level_files(&files);
    let analyzer = Analyzer::new(&workspace);
    let declaration = uri("/src/lib/level.src");
    let import = uri("/src/lib/hero.src");

    let zone_files = apply(
        &files,
        &analyzer
            .rename(&declaration, Position::new(2, 14), "Zone")
            .expect("renameable"),
    );
    let local = apply(
        &files,
        &analyzer
            .rename(&import, Position::new(1, 10), "Stage")
            .expect("renameable"),
    );

    assert_eq!(diagnostics(&workspace, &files), Vec::<String>::new());
    assert_eq!(
        zone_files
            .iter()
            .map(|(_, text)| text.as_str())
            .collect::<Vec<_>>(),
        [
            "// A level.\nexport class Zone\n  constructor(width)\n    self.width = width\n  end function\nend class",
            "#import {Zone} from \"level.src\"\nexport step = function(level: Zone)\n  return level.width\nend function",
            "#import {Zone} from \"../src/lib/level.src\"\nprint Zone.create(1).width",
            "#import {Zone} from \"lib/level.src\"\n#import {step} from \"lib/hero.src\"\nlevel = Zone.create(3)\nprint step(level)",
        ]
    );
    assert_eq!(
        diagnostics(&load_level_files(&zone_files), &zone_files),
        Vec::<String>::new()
    );
    assert_eq!(
        local[1].1,
        "#import {Level as Stage} from \"level.src\"\nexport step = function(level: Level)\n  return level.width\nend function"
    );
    assert_eq!(
        diagnostics(&load_level_files(&local), &local),
        Vec::<String>::new()
    );
}

#[test]
fn should_list_the_uses_of_an_exported_class_from_a_use_in_an_importing_file() {
    let files = level_files();
    let workspace = load_level_files(&files);

    let references =
        places(Analyzer::new(&workspace).references(&uri("/src/main.src"), Position::new(3, 9)));

    assert_eq!(
        references,
        places_of([
            ("/src/lib/hero.src", 1, 10),
            ("/src/lib/hero.src", 2, 31),
            ("/src/lib/level.src", 2, 14),
            ("/src/main.src", 1, 10),
            ("/src/main.src", 3, 9),
            ("/tests/probe.src", 1, 10),
            ("/tests/probe.src", 2, 7),
        ])
    );
}

#[test]
fn should_report_a_rename_to_a_name_that_is_taken() {
    for (source, name, conflict) in [
        (
            "f = function(count)\n  |total = 1\n  return total + count\nend function",
            "count",
            "1:14",
        ),
        (
            "total = 1\nf = function()\n  |one = 2\n  return total + one\nend function",
            "total",
            "1:1",
        ),
        (
            "|total = 1\nf = function()\n  one = 2\n  return total + one\nend function",
            "one",
            "3:3",
        ),
        ("|total = 1\nprint total", "print", "built-in"),
        ("Log = {}\nLog.|read = 1\nLog.write = 2", "write", "3:5"),
        (
            "Log = {}\nLog.write = 2\nFile = new Log\nFile.|read = 1",
            "write",
            "2:5",
        ),
        (
            "Log = {}\nLog.|write = 2\nFile = new Log\nFile.read = 1",
            "read",
            "4:6",
        ),
    ] {
        assert_eq!(
            rename_conflict(source, name).as_deref(),
            Some(conflict),
            "{source}"
        );
    }
}

#[test]
fn should_rename_to_a_name_that_only_unrelated_code_uses() {
    for (source, name) in [
        (
            "f = function()\n  |total = 1\n  return total\nend function\ng = function()\n  sum = 2\n  return sum\nend function",
            "sum",
        ),
        (
            "Log = {}\nLog.|read = 1\nFile = {}\nFile.write = 2",
            "write",
        ),
        ("Log = {}\nLog.|read = 1", "print"),
        ("|total = 1\nprint total", "total"),
    ] {
        assert_eq!(rename_conflict(source, name), None, "{source}");
    }
}
