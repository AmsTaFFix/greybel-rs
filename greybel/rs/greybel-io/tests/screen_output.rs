use greybel_io::{Output, PrintOptions, TextScreen};
use greybel_terminal_extension::{Command, CommandBatch};

use crate::support::screen_output::{
    PLACEMENT, create_flat_scene, create_frame_changes, create_screen, create_space_scene,
    read_commands, replay,
};
use crate::support::text_screen::print;

#[test]
fn should_recreate_the_lines_and_flat_scene_of_a_screen() {
    let screen = create_screen(&create_flat_scene());
    let copy = replay(&screen);

    let frame = screen
        .scene_model()
        .region_layout()
        .scene
        .expect("a shown frame");

    assert_eq!((frame.objects.len(), frame.images.len()), (5, 2));
    assert!(
        read_commands(&screen)
            .iter()
            .any(|command| matches!(command, Command::ShadedImage { image: 2, .. })),
        "the shaded and blended image uploads as a shaded image"
    );
    assert_eq!(copy.lines(), ["first", "second", ""]);
    assert_eq!(copy.lines(), screen.lines());
    assert_eq!(
        copy.scene_model().region_layout(),
        screen.scene_model().region_layout()
    );
    assert_eq!(copy.scene_model().memory(), screen.scene_model().memory());
    assert_eq!(copy.size(), screen.size());
    assert!(copy.is_scroll_lock_active());
    assert_eq!(copy.to_output(), screen.to_output());
}

#[test]
fn should_recreate_a_space_scene() {
    let screen = create_screen(&create_space_scene());
    let copy = replay(&screen);

    assert_eq!(
        screen
            .scene_model()
            .region_layout()
            .scene
            .map(|frame| frame.objects.len()),
        Some(5)
    );

    assert_eq!(
        copy.scene_model().region_layout(),
        screen.scene_model().region_layout()
    );
    assert_eq!(
        copy.scene_model().triangle_count(),
        screen.scene_model().triangle_count()
    );
    assert_eq!(copy.scene_model().memory(), screen.scene_model().memory());
    assert_eq!(copy.to_output(), screen.to_output());
}

#[test]
fn should_recreate_edited_lines_and_continue_them_as_the_screen_does() {
    let mut screen = TextScreen::default();

    print(&mut screen, "one", false);
    print(&mut screen, "two", false);
    print(&mut screen, "three", false);
    print(
        &mut screen,
        &CommandBatch::write_commands(&[
            Command::ReplaceLine {
                index: 0,
                text: "split\nline".to_owned(),
            },
            Command::ReplaceLine {
                index: 1,
                text: CommandBatch::write_commands(&[Command::Show]),
            },
        ]),
        false,
    );
    screen.print(
        "open",
        PrintOptions {
            new_line: false,
            replace: false,
        },
    );
    print(
        &mut screen,
        &CommandBatch::write_commands(&[Command::ReplaceLine {
            index: 0,
            text: String::new(),
        }]),
        false,
    );

    let mut copy = replay(&screen);

    assert_eq!(copy.lines(), screen.lines());

    for current in [&mut screen, &mut copy] {
        current.print(
            "end",
            PrintOptions {
                new_line: false,
                replace: true,
            },
        );
        print(
            current,
            &CommandBatch::write_commands(&[Command::RemoveLines { count: 1 }]),
            false,
        );
    }

    assert_eq!(copy.lines(), screen.lines());
}

#[test]
fn should_show_the_shown_frame_and_retain_the_changes_after_it() {
    let mut screen = create_screen(&create_flat_scene());

    print(
        &mut screen,
        &CommandBatch::write_commands(&create_frame_changes()),
        false,
    );

    let mut copy = replay(&screen);
    let initial_frame = copy
        .scene_model()
        .region_layout()
        .scene
        .expect("a shown frame");

    assert_eq!(
        initial_frame
            .objects
            .iter()
            .find(|object| object.id == 1)
            .map(|sprite| (sprite.object.placement.x, sprite.object.placement.y)),
        Some((PLACEMENT.x, PLACEMENT.y))
    );
    assert_eq!(
        copy.scene_model().region_layout(),
        screen.scene_model().region_layout()
    );
    assert_eq!(copy.scene_model().memory(), screen.scene_model().memory());
    assert_eq!(copy.to_output(), screen.to_output());

    for current in [&mut screen, &mut copy] {
        print(
            current,
            &CommandBatch::write_commands(&[Command::Show]),
            false,
        );
    }

    let frame = copy
        .scene_model()
        .region_layout()
        .scene
        .expect("a shown frame");
    let sprite = frame
        .objects
        .iter()
        .find(|object| object.id == 1)
        .expect("the sprite");

    assert_eq!(
        (sprite.object.placement.x, sprite.object.placement.y),
        (9.0, 8.0)
    );
    assert_eq!(
        copy.scene_model()
            .region_layout()
            .scene
            .map(|frame| frame.area),
        screen
            .scene_model()
            .region_layout()
            .scene
            .map(|frame| frame.area),
    );
    assert_eq!(
        copy.scene_model().region_layout(),
        screen.scene_model().region_layout()
    );
}

#[test]
fn should_recreate_a_new_screen_with_no_output() {
    assert_eq!(TextScreen::default().to_output(), Vec::<Output>::new());
}
