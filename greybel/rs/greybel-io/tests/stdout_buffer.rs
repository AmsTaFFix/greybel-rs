use std::time::Duration;

use greybel_io::{Output, Stdout, *};
use greybel_test_support::editor::io::create_line;

use crate::support::stdout_buffer::{batches, create_stdout, print, read_updates, read_work_times};

#[test]
fn should_report_work_time_without_waits_since_the_previous_batch() {
    let (stdout, time) = create_stdout();

    time.advance(Duration::from_millis(3));
    print(&stdout, "first");
    time.advance(Duration::from_millis(7));
    stdout.start_wait();
    stdout.flush();
    time.advance(Duration::from_millis(250));
    stdout.finish_wait();
    time.advance(Duration::from_millis(11));
    print(&stdout, "second");
    stdout.start_wait();
    stdout.flush();
    time.advance(Duration::from_millis(250));

    assert_eq!(
        read_work_times(&stdout),
        [
            Some(Duration::from_millis(3)),
            Some(Duration::from_millis(18)),
        ]
    );
}

#[test]
fn should_end_in_game_updates_with_game_frames_and_the_hooks_work() {
    let (stdout, time) = create_stdout();
    let game_frame = GameFrame {
        time_microseconds: 1_000,
        layout_microseconds: None,
        character_count: None,
        extension_microseconds: None,
        command_character_count: None,
        show_count: None,
        png: None,
        capture_microseconds: None,
    };

    stdout.use_game_frames();
    time.advance(Duration::from_millis(40));
    print(&stdout, "first");
    stdout.flush();
    stdout.report_work(Duration::from_millis(2));
    stdout.report_work(Duration::from_millis(3));
    print(&stdout, "second");
    stdout.flush();
    stdout.end_update(TerminalUpdate {
        game_frame: Some(game_frame.clone()),
        ..TerminalUpdate::default()
    });
    stdout.end_update(TerminalUpdate::default());
    print(&stdout, "third");
    stdout.end_update(TerminalUpdate::default());

    assert_eq!(
        batches(&stdout),
        [
            vec![create_line("first")],
            vec![create_line("second")],
            Vec::new(),
            vec![create_line("third")],
        ]
    );
    assert_eq!(
        read_updates(&stdout),
        [
            None,
            None,
            Some(TerminalUpdate {
                work_microseconds: Some(5_000),
                game_frame: Some(game_frame),
                ..TerminalUpdate::default()
            }),
            Some(TerminalUpdate::default()),
        ]
    );
}

#[test]
fn should_show_only_the_first_print_before_the_interval() {
    let (stdout, _time) = create_stdout();

    print(&stdout, "a");
    print(&stdout, "b");
    print(&stdout, "c");
    stdout.flush_if_due();
    assert_eq!(batches(&stdout), [vec![create_line("a")]]);
}

#[test]
fn should_show_the_waiting_prints_once_the_interval_passed() {
    let (stdout, time) = create_stdout();

    print(&stdout, "a");
    print(&stdout, "b");
    print(&stdout, "c");
    stdout.flush_if_due();
    time.advance(DEFAULT_INTERVAL);
    print(&stdout, "d");
    assert_eq!(
        batches(&stdout),
        [
            vec![create_line("a")],
            vec![create_line("b"), create_line("c"), create_line("d")]
        ]
    );
}

#[test]
fn should_show_the_queue_on_a_yield_once_the_interval_passed() {
    let (stdout, time) = create_stdout();

    print(&stdout, "a");
    print(&stdout, "b");
    time.advance(DEFAULT_INTERVAL);
    stdout.flush_if_due();
    assert_eq!(
        batches(&stdout),
        [vec![create_line("a")], vec![create_line("b")]]
    );
}

#[test]
fn should_queue_prints_while_the_queue_is_under_its_capacity() {
    let (stdout, _) = create_stdout();
    let stdout = stdout.with_capacity(2);

    print(&stdout, "a");
    print(&stdout, "b");
    assert_eq!(batches(&stdout).len(), 1);
}

#[test]
fn should_show_a_full_queue_without_waiting() {
    let (stdout, _) = create_stdout();
    let stdout = stdout.with_capacity(2);

    print(&stdout, "a");
    print(&stdout, "b");
    print(&stdout, "c");
    assert_eq!(
        batches(&stdout),
        [
            vec![create_line("a")],
            vec![create_line("b"), create_line("c")]
        ]
    );
}

#[test]
fn should_keep_the_output_before_a_clear_in_its_batch() {
    let (stdout, _) = create_stdout();

    print(&stdout, "shown");
    print(&stdout, "wiped");
    stdout.clear();
    print(&stdout, "after");
    stdout.flush();
    assert_eq!(
        batches(&stdout),
        [
            vec![create_line("shown")],
            vec![create_line("wiped"), Output::Clear, create_line("after")]
        ]
    );
}

#[test]
fn should_flush_pre_clear_output_after_interval() {
    let (stdout, time) = create_stdout();

    print(&stdout, "start");
    stdout.clear();
    print(&stdout, "frame 1");
    time.advance(DEFAULT_INTERVAL);
    stdout.clear();
    print(&stdout, "frame 2");
    stdout.flush();
    assert_eq!(
        batches(&stdout),
        [
            vec![create_line("start")],
            vec![Output::Clear, create_line("frame 1")],
            vec![Output::Clear, create_line("frame 2")]
        ]
    );
}

#[test]
fn should_show_every_print_with_a_zero_interval() {
    let (stdout, _) = create_stdout();
    let stdout = stdout.with_interval(Duration::ZERO);

    print(&stdout, "a");
    print(&stdout, "b");
    assert_eq!(
        batches(&stdout),
        [vec![create_line("a")], vec![create_line("b")]]
    );
}

#[test]
fn should_show_nothing_on_a_flush_with_nothing_queued() {
    let (stdout, _) = create_stdout();

    stdout.flush();
    assert!(batches(&stdout).is_empty());
}

#[test]
fn should_show_nothing_on_a_due_flush_with_nothing_queued() {
    let (stdout, _) = create_stdout();

    stdout.flush();
    stdout.flush_if_due();
    assert!(batches(&stdout).is_empty());
}
