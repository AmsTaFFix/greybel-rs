use std::time::Duration;

use greybel_interpreter::{PrintOptions, Stdout};

#[path = "support/terminal.rs"]
mod support;

use support::create_output;

#[test]
fn should_send_a_batch_every_200_ms_the_program_runs() {
    let (output, sent, clock) = create_output();

    output.print("one", PrintOptions::default());
    clock.advance(Duration::from_millis(150));
    output.print("two", PrintOptions::default());
    clock.advance(Duration::from_millis(100));
    output.flush_if_due();
    output.print("three", PrintOptions::default());
    output.send();

    assert_eq!(*sent.0.borrow(), ["one\ntwo", "three"]);
}

#[test]
fn should_keep_the_batch_on_a_flush() {
    let (output, sent, _) = create_output();

    output.print("one", PrintOptions::default());
    output.flush();

    assert!(sent.0.borrow().is_empty());
}

#[test]
fn should_keep_the_last_160000_characters_of_a_batch() {
    let (output, sent, _) = create_output();

    output.print(&"a".repeat(100_000), PrintOptions::default());
    output.print(&"b".repeat(100_000), PrintOptions::default());
    output.send();

    let texts = sent.0.borrow();
    let text = &texts[0];

    assert_eq!(text.len(), 160_000 + 1);
    assert!(text.starts_with(&"a".repeat(60_000)));
}

#[test]
fn should_count_the_batch_in_utf16_units() {
    let (output, sent, _) = create_output();

    output.print(&"é".repeat(100_000), PrintOptions::default());
    output.print(&"b".repeat(100_000), PrintOptions::default());
    output.send();

    let texts = sent.0.borrow();
    let text = &texts[0];

    assert_eq!(text.encode_utf16().count(), 160_000 + 1);
    assert!(text.starts_with(&"é".repeat(60_000)));
}

#[test]
fn should_report_the_units_the_limit_discards() {
    let (output, sent, _) = create_output();

    output.print(&"a".repeat(100_000), PrintOptions::default());
    output.print(&"b".repeat(100_000), PrintOptions::default());
    output.print("c", PrintOptions::default());

    assert_eq!(*sent.1.borrow(), [40_000, 1]);
}

#[test]
fn should_delay_the_lines_with_the_window_ops_and_send_both_after_the_pause() {
    let (output, sent, clock) = create_output();
    let window = output
        .gui()
        .state()
        .create_window("T".to_owned(), (400, 300), "app".to_owned(), 0)
        .expect("no window is open");

    output.send();
    clock.advance(Duration::from_millis(50));
    output.gui().state().show_window(window);
    output.print("line", PrintOptions::default());
    output.send();

    let pause = output.pause();
    let queue_state = (output.gui().state().has_ops(), sent.0.borrow().len());

    clock.advance(Duration::from_millis(150));
    output.flush_if_due();

    assert_eq!(pause, Some(Duration::from_millis(150)));
    assert_eq!(queue_state, (true, 0));
    assert!(!output.gui().state().has_ops());
    assert_eq!(*sent.0.borrow(), ["line"]);
    assert_eq!(output.pause(), None);
}

#[test]
fn should_flush_output_at_once_for_a_debugger_stop() {
    let (output, sent, clock) = create_output();
    let window = output
        .gui()
        .state()
        .create_window("T".to_owned(), (400, 300), "app".to_owned(), 0)
        .expect("no window is open");

    output.send();
    clock.advance(Duration::from_millis(50));
    output.gui().state().show_window(window);
    output.print("line", PrintOptions::default());
    output.send();
    output.send_now();

    assert!(!output.gui().state().has_ops());
    assert_eq!(*sent.0.borrow(), ["line"]);
    assert_eq!(output.pause(), None);
}
