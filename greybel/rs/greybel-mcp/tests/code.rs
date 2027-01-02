use std::path::Path;

use serde_json::json;

use crate::support::code::{
    BUILTIN_CALL_MAIN, GAME, LAUNCHER, LIB, MAIN_WITH_IMPORT, MEMBER_MAIN, MENU,
    NESTED_BASE_CLASS_FILES, NESTED_PROJECT_FILES, NESTED_SHARED_CALL_FILES, OVERRIDE_MAIN,
    SAVE_SLOTS, SHARED_CALL_MAIN, UNREACHABLE_HELPERS, UNREACHABLE_MAIN, UNREACHABLE_POTION,
    create_menu_project, create_project, create_project_from_files, format_path,
};
use crate::support::{Client, create_options, run};

#[test]
fn should_list_the_symbols_of_a_file_as_a_tree() {
    let folder = create_project("symbols");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (symbols, is_error) = client
            .call(
                "document_symbols",
                json!({ "path": format_path(&folder, "lib.src") }),
            )
            .await;

        assert!(!is_error, "{symbols}");
        assert!(symbols.starts_with("variable App"), "{symbols}");
        assert!(symbols.contains("\n  property utils"), "{symbols}");
        assert!(
            symbols.contains("\n    function format: function(value: string): string  (lines 6-8)"),
            "{symbols}"
        );
    });
}

#[test]
fn should_find_symbols_by_part_of_their_name_path() {
    let folder = create_project("find");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (symbol_text, _) = client
            .call(
                "find_symbol",
                json!({ "query": "utils.form", "path": folder.display().to_string(), "include_code": true }),
            )
            .await;
        let (no_match_text, _) = client
            .call(
                "find_symbol",
                json!({ "query": "nothing", "path": folder.display().to_string() }),
            )
            .await;

        assert!(
            symbol_text
                .starts_with("function App.utils.format: function(value: string): string at "),
            "{symbol_text}"
        );
        assert!(symbol_text.contains("lib.src:6:"), "{symbol_text}");
        assert!(
            symbol_text.contains("\n  Wraps a value in brackets.\n"),
            "{symbol_text}"
        );
        assert!(
            symbol_text.contains("return \"[\" + value + \"]\""),
            "{symbol_text}"
        );
        assert_eq!(no_match_text, "No symbol matches \"nothing\".");
    });
}

#[test]
fn should_find_and_list_the_symbols_of_greybel_library_modules_with_their_code() {
    let folder = create_project("find");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (symbol_text, is_error) = client
            .call(
                "find_symbol",
                json!({ "query": "scene.palette", "path": folder.display().to_string(), "include_code": true }),
            )
            .await;
        let (symbols, is_symbols_error) = client
            .call("document_symbols", json!({ "path": "greybel:scene" }))
            .await;
        let (module_text, is_module_error) = client
            .call(
                "find_symbol",
                json!({ "query": "columns", "path": "greybel:scene" }),
            )
            .await;

        assert!(!is_error, "{symbol_text}");
        assert!(symbol_text.contains("scene.palette"), "{symbol_text}");
        assert!(symbol_text.contains("greybel:scene:"), "{symbol_text}");
        assert!(
            symbol_text.contains("queue.add(encode_palette(first, values))"),
            "{symbol_text}"
        );
        assert!(!is_symbols_error, "{symbols}");
        assert!(symbols.contains("columns"), "{symbols}");
        assert!(!is_module_error, "{module_text}");
        assert!(module_text.contains("scene.Image.columns"), "{module_text}");
        assert!(!module_text.contains("termbase"), "{module_text}");

        let (codec_text, is_codec_error) = client
            .call("document_symbols", json!({ "path": "greybel:termbase" }))
            .await;

        assert!(is_codec_error, "{codec_text}");
        assert!(
            codec_text.contains("greybel:termbase is internal to Greybel's library modules"),
            "{codec_text}"
        );
    });
}

#[test]
fn should_find_symbols_in_the_request_file_imports() {
    let folder = create_project("find-imports");
    let main = format_path(&folder, "main.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "find_symbol",
                json!({ "query": "App.utils.format", "path": main }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(text.starts_with("function App.utils.format:"), "{text}");
        assert!(text.contains("lib.src:6:"), "{text}");
    });
}

#[test]
fn should_find_references_describe_and_list_calls_by_symbol_name() {
    let folder = create_project("navigate");
    let main = format_path(&folder, "main.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let target = json!({ "symbol": "App.utils.format", "path": folder.display().to_string() });
        let (references, _) = client.call("find_references", target.clone()).await;
        let (description, _) = client.call("describe", target.clone()).await;
        let (callers, _) = client
            .call(
                "call_hierarchy",
                json!({ "symbol": "format", "path": folder.display().to_string(), "direction": "callers" }),
            )
            .await;
        let (callees, _) = client
            .call(
                "call_hierarchy",
                json!({ "path": main, "line": 2, "column": 1, "direction": "callees" }),
            )
            .await;

        assert!(references.contains("main.src:3:"), "{references}");
        assert!(
            references.contains(": return App.utils.format(\"hi \" + name)"),
            "{references}"
        );
        assert!(
            description.contains("Wraps a value in brackets."),
            "{description}"
        );
        assert!(
            description.contains("\n\n- `value`: what to wrap"),
            "{description}"
        );
        assert!(description.contains("Defined at:\n"), "{description}");
        assert!(
            callers.contains("Called by:\n  function greet at "),
            "{callers}"
        );
        assert!(
            callees.contains("Calls:\n  function App.utils.format at "),
            "{callees}"
        );
    });
}

#[test]
fn should_find_references_through_the_request_file_includes() {
    let folder = create_project_from_files(
        "include-references",
        &[
            ("main.src", "#include \"sprites.src\"\nmarkDirty(1, 2)\n"),
            (
                "sprites.src",
                "markDirty = function(a, b)\n\treturn a + b\nend function\nmarkDirty(3, 4)\n",
            ),
        ],
    );

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (references, is_error) = client
            .call(
                "find_references",
                json!({ "symbol": "markDirty", "path": format_path(&folder, "main.src") }),
            )
            .await;

        assert!(!is_error, "{references}");
        assert!(references.contains("main.src:2:"), "{references}");
        assert!(references.contains("sprites.src:4:"), "{references}");
    });
}

#[test]
fn should_ask_for_the_full_name_of_an_ambiguous_symbol() {
    let folder = create_project("ambiguous");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (error, is_error) = client
            .call(
                "describe",
                json!({ "symbol": "x", "path": folder.display().to_string() }),
            )
            .await;
        let (local_description, _) = client
            .call(
                "describe",
                json!({ "symbol": "second.x", "path": folder.display().to_string() }),
            )
            .await;

        assert!(is_error, "{error}");
        assert!(error.contains("first.x at "), "{error}");
        assert!(error.contains("second.x at "), "{error}");
        assert!(
            local_description.contains("main.src:10:"),
            "{local_description}"
        );
    });
}

#[test]
fn should_rename_a_symbol_in_every_file() {
    let folder = create_project("rename");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let create_rename_arguments = |dry_run: bool| {
            json!({
                "symbol": "App.utils.format",
                "path": folder.display().to_string(),
                "new_name": "wrap",
                "dry_run": dry_run
            })
        };
        let (preview, _) = client.call("rename", create_rename_arguments(true)).await;
        let original_text = std::fs::read_to_string(folder.join("lib.src")).expect("reads");
        let (rename_text, is_error) = client.call("rename", create_rename_arguments(false)).await;
        let (error, is_invalid_name) = client
            .call(
                "rename",
                json!({ "symbol": "greet", "path": folder.display().to_string(), "new_name": "not a name" }),
            )
            .await;

        assert!(
            preview.starts_with("Would rename 2 occurrences in 2 files:"),
            "{preview}"
        );
        assert_eq!(original_text, LIB);
        assert!(!is_error, "{rename_text}");
        assert!(
            std::fs::read_to_string(folder.join("lib.src"))
                .expect("reads")
                .contains("App.utils.wrap = function(value)")
        );
        assert!(
            std::fs::read_to_string(folder.join("main.src"))
                .expect("reads")
                .contains("return App.utils.wrap(\"hi \" + name)")
        );
        assert!(is_invalid_name, "{error}");
    });
}

#[test]
fn should_rename_an_exported_class_with_its_named_imports_uses_and_annotations() {
    let folder = create_project_from_files(
        "rename-import",
        &[
            ("greybel.json", r#"{ "entries": ["src/main.src"] }"#),
            ("src/lib/level.src", "export class Level\nend class\n"),
            (
                "src/main.src",
                "#import {Level} from \"lib/level.src\"\nstep = function(level: Level)\nend function\nlevel = Level.create\n",
            ),
        ],
    );
    let main = format_path(&folder, "src/main.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (references, _) = client
            .call(
                "find_references",
                json!({ "path": main, "line": 4, "column": 9 }),
            )
            .await;
        let (rename_text, is_error) = client
            .call(
                "rename",
                json!({ "path": format_path(&folder, "src/lib/level.src"), "line": 1, "column": 14, "new_name": "Zone" }),
            )
            .await;

        assert!(references.starts_with("4 references:"), "{references}");
        assert!(references.contains("level.src:1:14"), "{references}");
        assert!(references.contains("main.src:2:24"), "{references}");
        assert!(!is_error, "{rename_text}");
        assert!(
            rename_text.starts_with("Renamed 4 occurrences in 2 files"),
            "{rename_text}"
        );
        assert_eq!(
            std::fs::read_to_string(&main).expect("reads"),
            "#import {Zone} from \"lib/level.src\"\nstep = function(level: Zone)\nend function\nlevel = Zone.create\n"
        );
    });
}

#[test]
fn should_find_and_rename_a_method_called_through_a_field_set_from_a_constructor_parameter() {
    let folder = create_project_from_files(
        "member-references",
        &[
            ("greybel.json", r#"{ "entries": ["src/main.src"] }"#),
            ("src/save_slots.src", SAVE_SLOTS),
            ("src/launcher.src", LAUNCHER),
            ("src/main.src", MEMBER_MAIN),
        ],
    );
    let read = |file: &str| std::fs::read_to_string(folder.join(file)).expect("reads");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let path = folder.display().to_string();
        let (references, _) = client
            .call(
                "find_references",
                json!({ "symbol": "SaveSlots.delete", "path": path }),
            )
            .await;
        let (preview, _) = client
            .call(
                "rename",
                json!({ "symbol": "SaveSlots.delete", "path": path, "new_name": "remove", "dry_run": true, "include_possible_uses": [format!("{}:7:17", format_path(&folder, "src/main.src"))] }),
            )
            .await;
        let (rename_text, is_error) = client
            .call(
                "rename",
                json!({ "symbol": "SaveSlots.delete", "path": path, "new_name": "remove" }),
            )
            .await;

        assert!(references.starts_with("2 references:"), "{references}");
        assert!(
            references.contains("launcher.src:9:21: return self.slots.delete(slot)"),
            "{references}"
        );
        assert!(
            references.contains("1 possible uses, whose receiver type is unknown:\n")
                && references.ends_with("main.src:7:17: return target.delete(3)"),
            "{references}"
        );
        assert!(
            preview
                .starts_with("Would rename 3 occurrences in 3 files, including 1 possible uses:"),
            "{preview}"
        );
        assert!(!is_error, "{rename_text}");
        assert!(
            rename_text.starts_with("Renamed 2 occurrences in 2 files:"),
            "{rename_text}"
        );
        assert!(
            rename_text.contains("Not renamed: 1 possible uses, whose receiver type is unknown.")
                && rename_text.ends_with("main.src:7:17: return target.delete(3)"),
            "{rename_text}"
        );
        assert!(read("src/launcher.src").contains("return self.slots.remove(slot)"));
        assert!(read("src/save_slots.src").contains("SaveSlots.remove = function(slot)"));
        assert!(read("src/main.src").contains("return target.delete(3)"));
    });
}

#[test]
fn should_rename_a_method_with_its_override_and_preserve_program_behavior() {
    let folder = create_project_from_files(
        "rename-override",
        &[
            ("greybel.json", r#"{ "entries": ["src/main.src"] }"#),
            ("src/main.src", OVERRIDE_MAIN),
        ],
    );
    let main = format_path(&folder, "src/main.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let path = folder.display().to_string();
        let (references, _) = client
            .call(
                "find_references",
                json!({ "symbol": "Dog.sound", "path": path }),
            )
            .await;
        let (callers, _) = client
            .call(
                "call_hierarchy",
                json!({ "path": main, "line": 11, "column": 38, "direction": "callers" }),
            )
            .await;
        let (rename_text, is_error) = client
            .call(
                "rename",
                json!({ "symbol": "Dog.sound", "path": path, "new_name": "noise" }),
            )
            .await;
        let (check_text, _) = client.call("check", json!({ "path": main })).await;
        let (run_text, is_run_error) = client.call("run", json!({ "path": main })).await;

        assert!(references.starts_with("3 references:"), "{references}");
        assert!(references.contains("main.src:6:2: sound()"), "{references}");
        assert!(
            references.contains("main.src:16:2: sound()"),
            "{references}"
        );
        assert!(
            callers.contains("main.src:6:2")
                && callers.contains("main.src:16:2")
                && callers.contains("Called by:\n"),
            "{callers}"
        );
        assert!(
            rename_text.starts_with("Renamed 3 occurrences in 1 files:"),
            "{rename_text}"
        );
        assert!(!is_error, "{rename_text}");
        assert!(
            !std::fs::read_to_string(&main)
                .expect("reads")
                .contains("sound")
        );
        assert!(check_text.contains("No problems found."), "{check_text}");
        assert!(!is_run_error, "{run_text}");
        assert!(
            run_text.contains("Rex says woof") && run_text.contains("Thing says ..."),
            "{run_text}"
        );
    });
}

#[test]
fn should_rename_the_methods_that_one_call_reaches_and_preserve_program_behavior() {
    let folder = create_project_from_files(
        "rename-shared-call",
        &[
            ("greybel.json", r#"{ "entries": ["src/main.src"] }"#),
            ("src/main.src", SHARED_CALL_MAIN),
        ],
    );
    let main = format_path(&folder, "src/main.src");
    let link = format!(
        "`Robot.describe` ({main}:16:2), because `thing.describe` at {main}:22:15 reaches both"
    );

    run(async {
        let mut client = Client::connect(create_options()).await;
        let target = |dry_run: bool| json!({ "path": main, "line": 6, "column": 2, "new_name": "meow", "dry_run": dry_run });
        let (references, _) = client
            .call(
                "find_references",
                json!({ "path": main, "line": 6, "column": 2 }),
            )
            .await;
        let (preview, _) = client.call("rename", target(true)).await;
        let (rename_text, is_error) = client.call("rename", target(false)).await;
        let (check_text, _) = client.call("check", json!({ "path": main })).await;
        let (run_text, is_run_error) = client.call("run", json!({ "path": main })).await;

        assert!(references.starts_with("3 references:"), "{references}");
        assert!(
            references.contains(&format!(
                "1 linked definitions, which rename renames with it:\n{link}"
            )),
            "{references}"
        );
        assert!(
            preview.starts_with("Would rename 3 occurrences in 1 files:")
                && preview.contains(&format!("Would also rename 1 linked definitions:\n{link}")),
            "{preview}"
        );
        assert!(!is_error, "{rename_text}");
        assert!(
            rename_text.starts_with("Renamed 3 occurrences in 1 files:")
                && rename_text.contains(&format!("Also renamed 1 linked definitions:\n{link}")),
            "{rename_text}"
        );
        assert!(
            !std::fs::read_to_string(&main)
                .expect("reads")
                .contains("describe")
        );
        assert!(check_text.contains("No problems found."), "{check_text}");
        assert!(!is_run_error, "{run_text}");
        assert!(
            run_text.contains("Tom mews") && run_text.contains("unit 7 beeps"),
            "{run_text}"
        );
    });
}

#[test]
fn should_refuse_to_rename_a_method_that_one_call_links_to_a_nested_project() {
    let folder = create_project_from_files("nested-shared-call", &NESTED_SHARED_CALL_FILES);
    let robot = folder.join("tools/other/src/lib/robot.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let main = format_path(&folder, "src/main.src");
        let (error, is_error) = client
            .call(
                "rename",
                json!({ "path": main, "line": 3, "column": 5, "new_name": "meow" }),
            )
            .await;

        assert!(is_error, "{error}");
        assert!(
            error.starts_with("Can't rename: code outside the project also uses it")
                && error.contains(&format!(
                    "{}:2:7",
                    format_path(&folder, "tools/other/src/lib/robot.src")
                )),
            "{error}"
        );
        assert_eq!(
            std::fs::read_to_string(&robot).expect("reads"),
            NESTED_SHARED_CALL_FILES[3].1
        );
    });
}

#[test]
fn should_refuse_to_rename_a_method_whose_use_also_calls_a_builtin_method() {
    let folder = create_project_from_files(
        "rename-builtin-call",
        &[
            ("greybel.json", r#"{ "entries": ["src/main.src"] }"#),
            ("src/main.src", BUILTIN_CALL_MAIN),
        ],
    );
    let main = format_path(&folder, "src/main.src");
    let note = format!("`target.push` at {main}:10:10 also calls the list method `push`");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let target = |dry_run: bool| json!({ "path": main, "line": 5, "column": 3, "new_name": "add", "dry_run": dry_run });
        let (references, _) = client
            .call(
                "find_references",
                json!({ "path": main, "line": 5, "column": 3 }),
            )
            .await;
        let (preview, is_preview_error) = client.call("rename", target(true)).await;
        let (error, is_error) = client.call("rename", target(false)).await;

        assert!(
            references.contains(&format!(
                "1 uses that also call a built-in method, so rename refuses:\n{note}"
            )),
            "{references}"
        );
        assert!(is_preview_error, "{preview}");
        assert!(is_error, "{error}");
        assert_eq!(error, format!("Can't rename: {note}"));
        assert_eq!(
            std::fs::read_to_string(folder.join("src/main.src")).expect("reads"),
            BUILTIN_CALL_MAIN
        );
    });
}

#[test]
fn should_find_and_rename_uses_in_unreachable_files_and_preserve_program_behavior() {
    let folder = create_project_from_files(
        "rename-unreachable",
        &[
            ("greybel.json", r#"{ "entries": ["src/main.src"] }"#),
            ("src/main.src", UNREACHABLE_MAIN),
            ("src/potion.src", UNREACHABLE_POTION),
            ("src/helpers.src", UNREACHABLE_HELPERS),
        ],
    );
    let main = format_path(&folder, "src/main.src");
    let potion = format_path(&folder, "src/potion.src");
    let helpers = format_path(&folder, "src/helpers.src");
    let possible_uses = [
        format!("{helpers}:2:16"),
        format!("{potion}:2:17"),
        format!("{potion}:7:16"),
    ];

    run(async {
        let mut client = Client::connect(create_options()).await;
        let target = |dry_run: bool| {
            json!({
                "path": main, "line": 8, "column": 2, "new_name": "worn", "dry_run": dry_run,
                "include_possible_uses": possible_uses
            })
        };
        let (references, _) = client
            .call(
                "find_references",
                json!({ "path": main, "line": 8, "column": 2 }),
            )
            .await;
        let (references_only_preview, _) = client
            .call(
                "rename",
                json!({ "path": main, "line": 8, "column": 2, "new_name": "worn", "dry_run": true }),
            )
            .await;
        let (preview, _) = client.call("rename", target(true)).await;
        let (rename_text, is_error) = client.call("rename", target(false)).await;
        let main_with_imports = std::fs::read_to_string(&main).expect("reads").replacen(
            "class Character",
            "#import potion from \"potion.src\"\nimport_code(\"/src/helpers.src\")\nclass Character",
            1,
        ) + "\nprint potion.coat(Character.create(\"Bo\"))\nprint weapon(Character.create(\"Cy\"))\n";

        std::fs::write(&main, main_with_imports).expect("writes");

        let (check_text, _) = client.call("check", json!({ "path": main })).await;
        let (run_text, is_run_error) = client.call("run", json!({ "path": main })).await;

        assert!(
            references.starts_with("2 references:")
                && references.contains(&format!(
                    "3 possible uses, whose receiver type is unknown:\n{helpers}:2:16: return holder.equipped(\"weapon\")\n{potion}:2:17: weapon = owner.equipped(\"weapon\")\n{potion}:7:16: return holder.equipped(\"weapon\")"
                )),
            "{references}"
        );
        assert!(
            references_only_preview.starts_with("Would rename 2 occurrences in 1 files:")
                && references_only_preview.contains("Not renamed: 3 possible uses"),
            "{references_only_preview}"
        );
        assert!(
            preview
                .starts_with("Would rename 5 occurrences in 3 files, including 3 possible uses:"),
            "{preview}"
        );
        assert!(!is_error, "{rename_text}");
        assert!(
            rename_text.starts_with("Renamed 5 occurrences in 3 files, including 3 possible uses:"),
            "{rename_text}"
        );
        assert!(check_text.contains("No problems found."), "{check_text}");
        assert!(!is_run_error, "{run_text}");
        assert!(
            run_text.contains("Ada holds a sword")
                && run_text.contains("You coat the sword.")
                && run_text.contains("\nsword"),
            "{run_text}"
        );
    });
}

#[test]
fn should_keep_the_uses_of_an_imported_module() {
    let folder = create_project_from_files(
        "rename-imported",
        &[
            ("greybel.json", r#"{ "entries": ["src/main.src"] }"#),
            ("src/main.src", MAIN_WITH_IMPORT),
            ("src/potion.src", UNREACHABLE_POTION),
        ],
    );
    let main = format_path(&folder, "src/main.src");
    let potion = format_path(&folder, "src/potion.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (references, _) = client
            .call(
                "find_references",
                json!({ "path": main, "line": 9, "column": 2 }),
            )
            .await;

        assert!(
            references.starts_with("3 references:")
                && references.contains(&format!("{potion}:7:16: return holder.equipped"))
                && references.contains(&format!(
                    "1 possible uses, whose receiver type is unknown:\n{potion}:2:17:"
                )),
            "{references}"
        );
    });
}

#[test]
fn should_refuse_to_rename_an_override_of_a_method_of_a_nested_project() {
    let folder = create_project_from_files("nested-override", &NESTED_BASE_CLASS_FILES);
    let base = folder.join("tools/other/src/lib/animal.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let main = format_path(&folder, "src/main.src");
        let (error, is_error) = client
            .call(
                "rename",
                json!({ "path": main, "line": 3, "column": 5, "new_name": "noise" }),
            )
            .await;

        assert!(is_error, "{error}");
        assert!(
            error.starts_with("Can't rename: code outside the project also uses it")
                && error.contains(&format!(
                    "{}:2:8",
                    format_path(&folder, "tools/other/src/lib/animal.src")
                )),
            "{error}"
        );
        assert_eq!(
            std::fs::read_to_string(&base).expect("reads"),
            NESTED_BASE_CLASS_FILES[3].1
        );
    });
}

#[test]
fn should_rename_only_the_chosen_possible_uses_and_skip_values_that_cant_be_the_method() {
    let folder = create_menu_project("possible-uses");
    let game = format_path(&folder, "src/game.src");
    let read = |file: &str| std::fs::read_to_string(folder.join(file)).expect("reads");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let path = folder.display().to_string();
        let create_rename_arguments = |dry_run: bool| {
            json!({
                "symbol": "Menu.move",
                "path": path,
                "new_name": "step_choice",
                "dry_run": dry_run,
                "include_possible_uses": [format!("{game}:6:8")]
            })
        };
        let (references, _) = client
            .call(
                "find_references",
                json!({ "symbol": "Menu.move", "path": path }),
            )
            .await;
        let (preview, _) = client.call("rename", create_rename_arguments(true)).await;
        let (rename_text, is_error) = client.call("rename", create_rename_arguments(false)).await;

        assert!(
            references.contains(&format!(
                "4 possible uses, whose receiver type is unknown:\n{game}:4:12: if enemy.move < 1 then enemy.move = enemy.move + 0.5\n{game}:4:45: if enemy.move < 1"
            )),
            "{references}"
        );
        assert!(!references.contains(&format!("{game}:3:")), "{references}");
        assert!(!references.contains("greybel:"), "{references}");
        assert_eq!(preview.replace("Would rename", "Renamed"), rename_text);
        assert!(!is_error, "{rename_text}");
        assert!(
            rename_text.starts_with("Renamed 3 occurrences in 3 files, including 1 possible uses:"),
            "{rename_text}"
        );
        assert!(
            rename_text.contains(&format!("{game}:6:8: menu.move(1)\n")),
            "{rename_text}"
        );
        assert!(
            rename_text.contains(&format!(
                "Not renamed: 3 possible uses, whose receiver type is unknown. Check each; rename the ones that are uses by hand, or rename again with their places in include_possible_uses:\n{game}:4:12: "
            )),
            "{rename_text}"
        );
        assert_eq!(
            read("src/game.src"),
            GAME.replace("  menu.move(1)", "  menu.step_choice(1)")
        );
        assert!(read("src/menu.src").contains("Menu.step_choice = function(action)"));
        assert!(read("src/main.src").contains("menu.step_choice(1)"));
    });
}

#[test]
fn should_list_names_passed_with_their_map_apart_and_rename_the_chosen_ones() {
    let main = "Log = {}\nLog.read = 1\nget = function(owner, name)\n  return owner[name]\nend function\nget(Log, \"read\")\n";
    let folder = create_project_from_files("passed-names", &[("main.src", main)]);
    let file = format_path(&folder, "main.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let path = folder.display().to_string();
        let create_rename_arguments = |places: &[String]| {
            json!({
                "symbol": "Log.read",
                "path": path,
                "new_name": "look",
                "dry_run": true,
                "include_possible_uses": places
            })
        };
        let (references, _) = client
            .call(
                "find_references",
                json!({ "symbol": "Log.read", "path": path }),
            )
            .await;
        let (preview, _) = client.call("rename", create_rename_arguments(&[])).await;
        let (selection, is_error) = client
            .call("rename", create_rename_arguments(&[format!("{file}:6:11")]))
            .await;
        let heading = "1 names passed with their map to a function that uses them as a key";

        assert!(references.contains(heading), "{references}");
        assert!(!references.contains("possible uses"), "{references}");
        assert!(
            preview.contains(&format!("Not renamed: {heading}.")),
            "{preview}"
        );
        assert!(!is_error, "{selection}");
        assert!(
            selection.contains("including 1 possible uses") && !selection.contains("Not renamed"),
            "{selection}"
        );
    });
}

#[test]
fn should_list_library_uses_apart_and_not_rename_them() {
    let folder = create_menu_project("library-uses");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let path = folder.display().to_string();
        let (references, _) = client
            .call(
                "find_references",
                json!({ "symbol": "Menu.send", "path": path }),
            )
            .await;
        let (removals, _) = client
            .call(
                "find_references",
                json!({ "symbol": "Menu.remove", "path": path }),
            )
            .await;
        let library_place = references
            .lines()
            .find_map(|line| line.strip_prefix("greybel:extension:"))
            .and_then(|line| line.split(": ").next())
            .map_or_else(
                || panic!("a use in greybel:extension:\n{references}"),
                |place| format!("greybel:extension:{place}"),
            );
        let (error, is_place_error) = client
            .call(
                "rename",
                json!({ "symbol": "Menu.send", "path": path, "new_name": "post", "include_possible_uses": [library_place] }),
            )
            .await;
        let (rename_text, is_error) = client
            .call(
                "rename",
                json!({ "symbol": "Menu.send", "path": path, "new_name": "post" }),
            )
            .await;

        assert!(
            references.contains("1 possible uses outside the project, whose receiver type is unknown:\ngreybel:extension:"),
            "{references}"
        );
        assert!(
            removals.contains("game.src:9:15: enemy.items.remove(0)")
                && !removals.contains("inventory.remove"),
            "{removals}"
        );
        assert!(!is_error, "{rename_text}");
        assert!(
            rename_text.contains(
                "Not renamed: 1 possible uses outside the project, which rename can't edit:\ngreybel:extension:"
            ),
            "{rename_text}"
        );
        assert!(is_place_error, "{error}");
        assert_eq!(
            error,
            format!("{library_place} is outside the project and can't be edited.")
        );
        assert!(
            std::fs::read_to_string(folder.join("src/menu.src"))
                .expect("reads")
                .contains("Menu.post = function(message)")
        );
    });
}

#[test]
fn should_write_nothing_when_a_file_of_the_rename_cant_be_written() {
    let folder = create_menu_project("read-only");
    let menu = folder.join("src/menu.src");
    let mut permissions = std::fs::metadata(&menu).expect("reads").permissions();

    permissions.set_readonly(true);
    std::fs::set_permissions(&menu, permissions.clone()).expect("sets the permissions");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let create_rename_arguments = |dry_run: bool| {
            json!({
                "symbol": "Menu.move",
                "path": folder.display().to_string(),
                "new_name": "step_choice",
                "dry_run": dry_run
            })
        };
        let (preview, is_preview_error) =
            client.call("rename", create_rename_arguments(true)).await;
        let (error, is_error) = client.call("rename", create_rename_arguments(false)).await;

        assert!(is_preview_error, "{preview}");
        assert!(is_error, "{error}");
        assert_eq!(preview, error);
        assert!(
            error.starts_with(&format!(
                "{} can't be written: ",
                format_path(&folder, "src/menu.src")
            )) && error.ends_with("No file was changed."),
            "{error}"
        );
        assert_eq!(
            std::fs::read_to_string(folder.join("src/main.src")).expect("reads"),
            crate::support::code::MENU_MAIN
        );
        assert_eq!(std::fs::read_to_string(&menu).expect("reads"), MENU);
    });

    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "the test folder is removed later"
    )]
    permissions.set_readonly(false);
    std::fs::set_permissions(&menu, permissions).expect("sets the permissions");
}

#[test]
fn should_list_and_apply_quick_fixes() {
    let folder = create_project("fixes");
    let file = format_path(&folder, "main.src");

    std::fs::write(&file, "value = 1\nprint(valeu)\n").expect("writes");

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (fixes, _) = client
            .call("quick_fixes", json!({ "path": file, "line": 2 }))
            .await;
        let number = fixes
            .lines()
            .find(|line| line.contains("Change to \"value\""))
            .and_then(|line| line.split('.').next())
            .unwrap_or_else(|| panic!("no fix to value:\n{fixes}"))
            .to_owned();
        let (apply_output, is_error) = client
            .call(
                "apply_fix",
                json!({ "path": file, "line": 2, "fix": number.parse::<u32>().expect("a number") }),
            )
            .await;

        assert!(!is_error, "{apply_output}");
        assert_eq!(
            std::fs::read_to_string(&file).expect("reads"),
            "value = 1\nprint(value)\n",
            "{fixes}\n{apply_output}"
        );
    });
}

#[test]
fn should_resolve_names_through_module_imports_and_skip_the_build_output() {
    let folder = create_project("modules");

    std::fs::write(
        folder.join("main.src"),
        "#import game from \"game.src\"\nupdate = function\n  game.shoot(1)\nend function\n",
    )
    .expect("writes");
    std::fs::write(
        folder.join("game.src"),
        "export shoot = function(x)\n  return x\nend function\n",
    )
    .expect("writes");
    std::fs::create_dir_all(folder.join("build")).expect("creates the folder");
    std::fs::write(
        folder.join("build/main.src"),
        "shoot = function(x)\nend function\n",
    )
    .expect("writes");

    let root = folder.display().to_string();

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (symbol_text, _) = client
            .call("find_symbol", json!({ "query": "shoot", "path": root }))
            .await;
        let (callers, is_error) = client
            .call(
                "call_hierarchy",
                json!({ "symbol": "game.shoot", "path": root, "direction": "callers" }),
            )
            .await;

        assert!(!symbol_text.contains("build"), "{symbol_text}");
        assert!(symbol_text.contains("game.src:1:8"), "{symbol_text}");
        assert!(!is_error, "{callers}");
        assert!(
            callers.contains("Called by:\n  function update at ")
                && callers.contains("main.src:3:8"),
            "{callers}"
        );
    });
}

#[test]
fn should_limit_find_symbol_to_a_folder_and_skip_folders_with_source_maps() {
    let folder = create_project_from_files(
        "symbol-folders",
        &[
            ("greybel.json", "{}"),
            (
                "src/main.src",
                "#import ray from \"ray.src\"\nframe = ray.cast(1)\n",
            ),
            (
                "src/ray.src",
                "cast = function(x)\n  return x\nend function\nmodule.exports = {\"cast\": @cast}\n",
            ),
            ("tools/frame_tool.src", "frame_count = 1\n"),
            ("build-tests/main.src", "frame_build = 1\n"),
            ("build-tests/.greybel-source-maps.json", "{}"),
        ],
    );
    let root = folder.display().to_string();
    let source = folder.join("src").display().to_string();
    let main = format_path(Path::new("src"), "main.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (in_source, _) = client
            .call("find_symbol", json!({ "query": "frame", "path": source }))
            .await;
        let (in_project, _) = client
            .call("find_symbol", json!({ "query": "frame", "path": root }))
            .await;
        let (references, _) = client
            .call(
                "find_references",
                json!({ "symbol": "cast", "path": folder.join("src/ray.src").display().to_string() }),
            )
            .await;

        assert!(
            in_source.contains(&main) && !in_source.contains("frame_tool"),
            "{in_source}"
        );
        assert!(
            in_project.contains("frame_tool") && !in_project.contains("frame_build"),
            "{in_project}"
        );
        assert!(references.contains(&format!("{main}:2:13")), "{references}");
    });
}

#[test]
fn should_keep_references_and_rename_out_of_a_nested_project() {
    let folder = create_project_from_files("nested-rename", &NESTED_PROJECT_FILES);
    let table = format_path(&folder, "src/lib/table.src");
    let nested_main = folder.join("tools/other/src/main.src");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let position = json!({ "path": table, "line": 1, "column": 1 });
        let target = |dry_run: bool| json!({ "path": table, "line": 1, "column": 1, "new_name": "ROWS", "dry_run": dry_run });
        let (references, _) = client.call("find_references", position).await;
        let (symbols, _) = client
            .call(
                "find_symbol",
                json!({ "query": "TABLE", "path": folder.display().to_string() }),
            )
            .await;
        let (preview, _) = client.call("rename", target(true)).await;
        let (rename_text, is_error) = client.call("rename", target(false)).await;

        assert!(references.starts_with("2 references:"), "{references}");
        assert!(!references.contains("tools"), "{references}");
        assert!(!symbols.contains("tools"), "{symbols}");
        assert!(
            preview.starts_with("Would rename 2 occurrences in 2 files:")
                && !preview.contains("tools"),
            "{preview}"
        );
        assert!(!is_error, "{rename_text}");
        assert_eq!(
            std::fs::read_to_string(&nested_main).expect("reads"),
            NESTED_PROJECT_FILES[5].1
        );
        assert!(
            std::fs::read_to_string(folder.join("src/main.src"))
                .expect("reads")
                .contains("ROWS.name")
        );
    });
}

#[test]
fn should_refuse_to_rename_a_global_of_a_nested_project() {
    let folder = create_project_from_files("nested-use", &NESTED_PROJECT_FILES);
    let main = folder.join("src/main.src");

    std::fs::write(
        &main,
        "import_code(\"/tools/other/src/lib/table.src\")\nprint(TABLE.name)\n",
    )
    .expect("writes");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let path = main.display().to_string();
        let target = |dry_run: bool| json!({ "path": path, "line": 2, "column": 7, "new_name": "ROWS", "dry_run": dry_run });
        let (references, _) = client
            .call(
                "find_references",
                json!({ "path": path, "line": 2, "column": 7 }),
            )
            .await;
        let (preview, is_preview_error) = client.call("rename", target(true)).await;
        let (error, is_error) = client.call("rename", target(false)).await;

        assert!(
            references.starts_with("1 references:")
                && references.contains("1 references outside the project:"),
            "{references}"
        );
        assert!(is_preview_error, "{preview}");
        assert!(is_error, "{error}");
        assert!(
            error.starts_with("Can't rename: code outside the project also uses it")
                && error.contains(&format!(
                    "{}:1:1",
                    format_path(&folder, "tools/other/src/lib/table.src")
                )),
            "{error}"
        );
        assert_eq!(
            std::fs::read_to_string(folder.join("tools/other/src/lib/table.src")).expect("reads"),
            NESTED_PROJECT_FILES[4].1
        );
    });
}

#[test]
fn should_list_callers_only_from_the_project_of_a_function() {
    let mut files = NESTED_PROJECT_FILES;

    files[1].1 = "draw = function\n  print(\"outer\")\nend function\n";
    files[2].1 = "import_code(\"/src/lib/table.src\")\nrun = function\n  draw\nend function\n";
    files[4].1 = "draw = function\n  print(\"other\")\nend function\n";
    files[5].1 = "import_code(\"/src/lib/table.src\")\nstep = function\n  draw\nend function\n";

    let folder = create_project_from_files("nested-callers", &files);

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (callers, is_error) = client
            .call(
                "call_hierarchy",
                json!({ "path": format_path(&folder, "src/lib/table.src"), "line": 1, "column": 1, "direction": "callers" }),
            )
            .await;

        assert!(!is_error, "{callers}");
        assert!(
            callers.contains("function run at ") && !callers.contains("step"),
            "{callers}"
        );
    });
}
