use greybel_api_reference::ApiReference;

use crate::support::Harness;
use crate::support::library::{collect_member_spans, find_link};
use crate::support::reader::{Link, MemberKind, Style, TypePart};
use crate::support::reference::{
    collect_spans, find_member, find_section, format_code, format_text, format_type_text,
};

#[test]
fn should_list_each_module_with_the_types_it_declares_in_the_libraries_tab() {
    let mut harness = Harness::new();

    let (overview, _) = harness.fetch_reference();

    let libraries: Vec<(&str, Option<&str>)> = overview
        .libraries
        .iter()
        .map(|entry| (entry.name.as_str(), entry.module.as_deref()))
        .collect();
    let scene = overview
        .libraries
        .iter()
        .find(|entry| entry.name == "greybel:scene")
        .expect("greybel:scene has a page");

    for (name, module) in [
        ("greybel:scene", None),
        ("Scene", Some("greybel:scene")),
        ("Image", Some("greybel:scene")),
        ("Sprite", Some("greybel:scene")),
        ("Tilemap", Some("greybel:scene")),
        ("ImageColumn", Some("greybel:scene")),
        ("ImageSpan", Some("greybel:scene")),
        ("ImageLine", Some("greybel:scene")),
        ("greybel:terminal", None),
        ("TerminalSize", Some("greybel:terminal")),
        ("greybel:util", None),
        ("Transaction", Some("greybel:util")),
        ("CommitResult", Some("greybel:util")),
        ("TerminalState", Some("greybel:terminal")),
        ("CommandFailure", Some("greybel:terminal")),
    ] {
        assert!(libraries.contains(&(name, module)), "{name}: {libraries:?}");
    }

    let image_class = overview
        .libraries
        .iter()
        .find(|entry| entry.name == "Image")
        .expect("Image has a page");

    assert_eq!(
        scene.members,
        [
            "Background",
            "Billboard",
            "Camera",
            "Image",
            "ImagePack",
            "Level",
            "LevelCamera",
            "LevelObject",
            "LitObject",
            "Mesh",
            "Plane",
            "Scene",
            "SceneObject",
            "Screen",
            "Shape",
            "Space",
            "Sprite",
            "Text",
            "Tilemap",
            "Wall",
            "World",
            "encode",
            "palette"
        ]
    );
    assert!(image_class.members.contains(&"columns".to_owned()));
    assert!(image_class.members.contains(&"width".to_owned()));
    assert!(
        !libraries.iter().any(|(name, _)| name.contains("termbase")),
        "{libraries:?}"
    );
}

#[test]
fn should_write_a_module_page_from_its_code_and_doc_comments() {
    let mut harness = Harness::new();

    let (_, sections) = harness.fetch_reference();

    let scene = find_section(&sections, "greybel:scene");
    let columns = find_member(find_section(&sections, "Image"), "columns");
    let MemberKind::Function {
        arguments, returns, ..
    } = &columns.kind
    else {
        panic!("columns is a function");
    };
    let column_types: Vec<String> = arguments[1].types.iter().map(format_type_text).collect();
    let has_name_part = arguments[1].types[0]
        .parts
        .iter()
        .any(|part| matches!(part, TypePart::Name { name } if name == "ImageColumn"));

    assert_eq!(scene.binding.as_deref(), Some("scene"));
    assert!(format_code(&scene.example).contains("#import scene from \"greybel:scene\""));
    assert!(format_code(&scene.example).contains("\tview.show"));
    assert!(
        format_text(&scene.description)
            .starts_with("A terminal scene docked above or below printed lines")
    );
    assert_eq!(arguments[1].name, "columns");
    assert_eq!(column_types, ["list<ImageColumn>"]);
    assert!(has_name_part);
    assert_eq!(
        returns.iter().map(format_type_text).collect::<Vec<_>>(),
        ["null"]
    );
    assert!(format_text(&columns.description).starts_with("Draw vertical strips of"));
    assert!(format_code(&columns.example).contains("screen.columns(wall, columns)"));
}

#[test]
fn should_write_the_declared_types_of_a_module() {
    let mut harness = Harness::new();

    let (_, sections) = harness.fetch_reference();

    let column = find_section(&sections, "ImageColumn");
    let size = find_section(&sections, "TerminalSize");
    let width = find_member(size, "width");

    assert_eq!(
        column.alias.as_ref().map(format_type_text).as_deref(),
        Some("[number, number, number, number, number, number, number]")
    );
    assert!(format_text(&column.description).starts_with("Image.columns entry"));
    assert!(
        format_code(&column.example).contains("clipped = [41, 0, 30, 7, 16 * 65536, 32768, 200]")
    );
    assert!(matches!(
        &width.kind,
        MemberKind::Value { r#type } if format_type_text(r#type) == "number"
    ));
    assert_eq!(format_text(&width.description), "Pixels.");

    let failure = find_section(&sections, "CommandFailure");
    let kind = find_member(failure, "kind");
    let failures = find_member(find_section(&sections, "TerminalState"), "failures");

    assert!(matches!(
        &kind.kind,
        MemberKind::Value { r#type } if format_type_text(r#type) == "string"
    ));
    assert!(format_text(&kind.description).contains("\"span_batch\""));
    assert!(format_text(&failure.description).contains("only the command's kind"));
    assert!(matches!(
        &failures.kind,
        MemberKind::Value { r#type } if format_type_text(r#type) == "list<CommandFailure>"
    ));
    assert!(!format_text(&failures.description).contains("failure's message"));
}

#[test]
fn should_write_the_internal_types_that_public_signatures_name() {
    let mut harness = Harness::new();

    let (overview, sections) = harness.fetch_reference();

    let entry = find_section(&sections, "KeyHistoryEntry");
    let key = find_member(entry, "key");
    let age = find_member(entry, "age");
    let search = harness.search("KeyHistory", &[]);
    let internal_types: Vec<&str> = overview
        .libraries
        .iter()
        .filter(|entry| ["OpenTransaction", "KeyPress", "Response"].contains(&entry.name.as_str()))
        .map(|entry| entry.name.as_str())
        .collect();

    assert!(
        overview
            .libraries
            .iter()
            .any(|entry| entry.name == "KeyHistoryEntry"
                && entry.module.as_deref() == Some("greybel:util")),
        "{:?}",
        overview.libraries
    );
    assert!(format_text(&entry.description).starts_with("A key press of a snapshot"));
    assert!(matches!(
        &key.kind,
        MemberKind::Value { r#type } if format_type_text(r#type) == "string"
    ));
    assert!(format_text(&key.description).contains("\"LeftArrow\""));
    assert!(matches!(
        &age.kind,
        MemberKind::Value { r#type } if format_type_text(r#type) == "number"
    ));
    assert_eq!(search.types, ["KeyHistoryEntry"]);
    assert!(internal_types.is_empty(), "{internal_types:?}");
}

#[test]
fn should_move_greybel_classes_from_the_api_to_the_admin_module() {
    let mut harness = Harness::new();

    let (overview, sections) = harness.fetch_reference();

    let admin = find_section(&sections, "greybel:admin");
    let exports: Vec<String> = admin.exports.iter().map(format_type_text).collect();

    for class in ["admin", "adminComputer", "adminNetwork"] {
        assert!(
            !overview.contents.iter().any(|entry| entry.name == class),
            "{class} is in the API tab"
        );
        assert!(
            overview.libraries.iter().any(
                |entry| entry.name == class && entry.module.as_deref() == Some("greybel:admin")
            ),
            "{class} is not on greybel:admin's page"
        );
    }

    assert!(!overview.tags.contains(&"greybel".to_owned()));
    assert_eq!(exports, ["admin", "null"]);
    assert!(
        find_member(find_section(&sections, "admin"), "tick")
            .tags
            .contains(&"greybel".to_owned())
    );
}

#[test]
fn should_find_library_functions_types_and_bindings() {
    let mut harness = Harness::new();

    let blit = harness.search("scene.image.blit", &[]);
    let span = harness.search("imagespan", &[]);
    let codec = harness.search("codec", &[]);

    assert!(
        blit.members
            .iter()
            .any(|path| path.owner == "Image" && path.name == "blit"),
        "{:?}",
        blit.members
    );
    assert_eq!(span.types, ["ImageSpan"]);
    assert!(codec.types.is_empty(), "{:?}", codec.types);
}

#[test]
fn should_document_the_snapshot_section_functions_of_greybel_util() {
    let mut harness = Harness::new();

    let search = harness.search("snapshot_sections", &[]);
    let (_, sections) = harness.fetch_reference();
    let util = find_section(&sections, "greybel:util");
    let disable = find_member(util, "disable_snapshot_sections");
    let enable = find_member(util, "enable_snapshot_sections");
    let names: Vec<&str> = search
        .members
        .iter()
        .map(|path| path.name.as_str())
        .collect();

    assert_eq!(
        names,
        ["disable_snapshot_sections", "enable_snapshot_sections"]
    );
    assert!(format_text(&disable.description).contains("\"transaction\" event doesn't fire"));
    assert!(format_text(&enable.description).contains("\"terminal\" (sizes and dock)"));
}

#[test]
fn should_link_the_types_and_members_that_library_descriptions_name() {
    let mut harness = Harness::new();

    let (_, sections) = harness.fetch_reference();
    let image = find_section(&sections, "Image");
    let columns = collect_member_spans(image, "columns");
    let text = collect_spans(&find_section(&sections, "Text").description);
    let text_size = collect_member_spans(find_section(&sections, "greybel:terminal"), "text_size");
    let level_links: Vec<&Link> = sections
        .iter()
        .flat_map(|section| &section.members)
        .flat_map(|member| collect_spans(&member.description))
        .filter(|span| span.text == "Level.place")
        .filter_map(|span| span.link.as_ref())
        .collect();
    let markdown = ApiReference::instance()
        .sections()
        .iter()
        .find(|section| section.name == "Image")
        .expect("an Image section")
        .to_markdown("greyscript");

    assert_eq!(
        find_link(&columns, "ImageColumn"),
        Some(&Link::Type {
            name: "ImageColumn".to_owned()
        })
    );
    assert!(
        columns
            .iter()
            .any(|span| span.text == "source" && span.style == Style::Code && span.link.is_none()),
        "{columns:?}"
    );
    assert_eq!(
        find_link(&text, "Screen.add_text"),
        Some(&Link::Member {
            owner: "Screen".to_owned(),
            name: "add_text".to_owned()
        })
    );
    assert!(
        text.iter().all(|span| span.link
            != Some(Link::Type {
                name: "Text".to_owned()
            })),
        "{text:?}"
    );
    assert!(
        text_size
            .iter()
            .all(|span| span.link.is_none() || span.text != "Text"),
        "{text_size:?}"
    );
    assert!(
        level_links.iter().all(|link| **link
            == Link::Member {
                owner: "World".to_owned(),
                name: "place".to_owned()
            }),
        "{level_links:?}"
    );
    assert!(!level_links.is_empty());
    assert!(markdown.contains("(see ImageColumn)"), "{markdown}");
}

#[test]
fn should_write_a_module_page_as_markdown_with_its_binding() {
    let reference = ApiReference::instance();
    let scene = reference
        .sections()
        .iter()
        .find(|section| section.name == "greybel:scene")
        .expect("a greybel:scene section");
    let types: Vec<&str> = reference
        .module_sections("greybel:scene")
        .map(|section| section.name.as_str())
        .collect();
    let class = reference
        .sections()
        .iter()
        .find(|section| section.name == "Image")
        .expect("an Image section");
    let markdown = scene.to_markdown("greyscript");
    let class_markdown = class.to_markdown("greyscript");

    assert!(markdown.starts_with("# greybel:scene\n"), "{markdown}");
    assert!(
        markdown.contains("## `scene.palette(colors: list<string>, first: number = 0): null`"),
        "{markdown}"
    );
    assert!(
        class_markdown
            .contains("## `Image.columns(source: Image, columns: list<ImageColumn>): null`"),
        "{class_markdown}"
    );
    assert_eq!(
        types,
        [
            "Background",
            "Billboard",
            "Camera",
            "Image",
            "ImagePack",
            "Level",
            "LevelCamera",
            "LevelObject",
            "LitObject",
            "Mesh",
            "Plane",
            "Scene",
            "SceneObject",
            "Screen",
            "Shape",
            "Space",
            "Sprite",
            "Text",
            "Tilemap",
            "Wall",
            "World",
            "ImageColumn",
            "ImageSpan",
            "ImageLine",
            "ScenePoint"
        ]
    );
}

#[test]
fn should_write_a_class_page_with_its_fields_and_methods() {
    let mut harness = Harness::new();

    let (_, sections) = harness.fetch_reference();

    let scene = find_section(&sections, "Scene");
    let screen = find_section(&sections, "Screen");
    let image = find_section(&sections, "Image");
    let names: Vec<&str> = scene
        .members
        .iter()
        .map(|member| member.name.as_str())
        .collect();
    let create = find_member(scene, "create");
    let width = find_member(scene, "width");
    let pack_create = find_member(find_section(&sections, "ImagePack"), "create");
    let MemberKind::Function {
        arguments, returns, ..
    } = &create.kind
    else {
        panic!("create is a function");
    };
    let argument_names: Vec<&str> = arguments
        .iter()
        .map(|argument| argument.name.as_str())
        .collect();

    assert_eq!(names[0], "create");
    assert!(names.contains(&"show") && names.contains(&"camera"));
    assert!(
        screen
            .members
            .iter()
            .any(|member| member.name == "add_sprite")
    );
    assert!(!names.contains(&"constructor"), "{names:?}");
    assert_eq!(create.tags, ["static"]);
    assert_eq!(pack_create.tags, ["static"]);
    assert!(find_member(scene, "show").tags.is_empty());
    assert_eq!(
        argument_names,
        ["x", "y", "width", "height", "scale", "background"]
    );
    assert!(arguments[4].optional);
    assert_eq!(
        returns.iter().map(format_type_text).collect::<Vec<_>>(),
        ["Scene"]
    );
    assert!(matches!(
        &width.kind,
        MemberKind::Value { r#type } if format_type_text(r#type) == "number"
    ));
    assert!(
        format_text(&scene.description)
            .starts_with("Terminal 2D scene with integer width × height scene pixels")
    );
    assert!(format_code(&scene.example).contains("scene.Scene.create(0, 0, 320, 200, 2)"));

    for class in ["Scene", "Level", "Space"] {
        let create = find_member(find_section(&sections, class), "create");

        assert!(
            format_text(&create.description).contains("1 to 1024 per side before scale"),
            "{class}: {:?}",
            create.description
        );
    }

    assert!(
        format_text(&find_member(image, "id").description).starts_with("Images take ids from 1 up"),
        "{:?}",
        find_member(image, "id").description
    );
}
