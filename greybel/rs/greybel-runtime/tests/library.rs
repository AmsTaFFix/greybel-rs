use std::time::Duration;

use greybel_io::TextScreen;
use greybel_terminal_extension::{CommandBatch, Rgba};

use crate::support::editor::Exit;
use crate::support::library::{EXAMPLE_IMPORTS, LibraryExample, WALLS_PATH};
use crate::support::{Harness, MAIN};

#[test]
fn should_run_every_example_of_the_library_modules() {
    let examples = LibraryExample::read_all();

    assert!(examples.len() > 30, "{}", examples.len());

    for example in examples {
        run_example(
            example.module,
            &format!("{EXAMPLE_IMPORTS}{}", example.code),
        );
    }
}

#[test]
fn should_show_the_packed_images_of_the_guide_example() {
    let guide =
        include_str!("../../../ts/greybel-api-reference-web/guide/chapters/greybel-libraries.md");
    let code = guide
        .split("```greyscript\n")
        .filter_map(|block| block.split_once("```").map(|(code, _)| code))
        .find(|code| code.contains("greybel.upload(walls)"))
        .expect("the guide's upload example");
    let screen = run_example("guide", code);
    let frame = screen
        .scene_model()
        .region_layout()
        .scene
        .expect("a shown frame");

    assert_eq!(
        *frame.images[&1].colors,
        [Rgba::from_rgba(0x0000_00ff), Rgba::from_rgba(0xffff_ffff)]
    );
}

fn run_example(module: &str, code: &str) -> TextScreen {
    let walls = LibraryExample::create_walls_module();
    let mut harness = Harness::new(&[(MAIN, code), (WALLS_PATH, walls.as_str())]);
    let launch = harness.launch(false, false);
    let exit = harness.wait_with_advance(launch, Duration::from_millis(50));
    let output = harness.terminal.print_log.borrow().join("\n");
    let text: Vec<&str> = output
        .lines()
        .filter(|line| !CommandBatch::is_line(line))
        .collect();
    let mut screen = TextScreen::default();

    for batch in harness.terminal.batches.borrow().iter() {
        screen.apply(batch);
    }

    let failures: Vec<&String> = screen
        .lines()
        .iter()
        .filter(|line| line.starts_with("terminal extension:"))
        .collect();

    assert_eq!(exit, Ok(Exit::Completion), "{module}:\n{code}\n{output}");
    assert!(
        !text
            .iter()
            .any(|line| line.contains("rror") || line.contains("failed")),
        "{module}:\n{code}\n{}",
        text.join("\n")
    );
    assert!(failures.is_empty(), "{module}:\n{code}\n{failures:?}");

    screen
}
