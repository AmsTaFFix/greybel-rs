use greyhack_script_window::{
    ActionOutcome, GuiEventType, GuiOp, Refusal, ScheduleDriver, WindowEventClock, WindowSchedule,
};

use crate::support::{create, create_host, login_form, open, show};

fn drive(events: &str, clock: WindowEventClock) -> ScheduleDriver {
    let schedule = WindowSchedule::from_json(events).expect("the schedule is valid");

    ScheduleDriver::new(&schedule, clock)
}

#[test]
fn should_perform_timed_events_through_the_client_rules() {
    let mut host = open(&login_form());
    let mut driver = drive(
        r#"[
            {"click": "ok", "at_seconds": 0.5},
            {"set": {"user": "eve"}, "at_seconds": 0.2},
            {"click": "title", "at_seconds": 0.6}
        ]"#,
        WindowEventClock::Start,
    );

    assert_eq!(driver.next_due(), Some(200));
    assert!(!driver.perform_due(&mut host, 100));
    assert!(driver.perform_due(&mut host, 550));

    let events = host.update(550);

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, GuiEventType::Click);
    assert_eq!(events[0].find_value("user"), Some("eve"));

    driver.perform_due(&mut host, 600);

    let outcomes: Vec<&ActionOutcome> = driver
        .records()
        .iter()
        .map(|record| &record.outcome)
        .collect();

    assert_eq!(
        outcomes,
        [
            &ActionOutcome::Success,
            &ActionOutcome::Success,
            &ActionOutcome::Refusal(Refusal::WrongKind {
                id: "title".to_owned(),
                kind: "label",
                action: "be clicked"
            })
        ]
    );
    assert_eq!(
        driver.format().expect("a report"),
        "Window events, in seconds since the program started:\n  0.55 s set user → performed (window 1)\n  0.55 s click ok → performed (window 1)\n  0.60 s \
         click title → refused: widget title (label) can't be clicked (window 1)"
    );
}

#[test]
fn should_count_from_the_target_window_being_shown() {
    let mut host = create_host();
    let mut driver = drive(
        r#"[{"close": true, "window": 2, "at_seconds": 0.1}]"#,
        WindowEventClock::Window,
    );

    host.apply(&[create(400, 300), show()], 1000)
        .expect("the ops apply");
    driver.observe(&host);

    assert_eq!(driver.next_due(), None);

    host.apply(&[GuiOp::close_window(1)], 2000)
        .expect("the ops apply");
    host.apply(&[create(400, 300)], 3000)
        .expect("the ops apply");
    host.apply(&[show()], 3500).expect("the ops apply");
    driver.observe(&host);

    assert_eq!(driver.next_due(), Some(3600));

    driver.perform_due(&mut host, 3600);

    assert!(host.window().is_none());
    assert_eq!(driver.records()[0].outcome, ActionOutcome::Success);
    assert_eq!(
        driver.format().expect("a report"),
        "Window events, in seconds since the program started (`at_seconds` counts from the window being shown: \
         window 2 at 3.50 s):\n  3.60 s close → performed (window 1)"
    );
}

#[test]
fn should_refuse_an_event_for_another_window() {
    let mut host = open(&login_form());
    let mut driver = drive(r#"[{"click": "ok", "window": 2}]"#, WindowEventClock::Start);

    driver.observe(&host);
    driver.perform_due(&mut host, 0);

    assert_eq!(
        driver.records()[0].outcome,
        ActionOutcome::OtherWindow { target: 2 }
    );
}

#[test]
fn should_start_on_the_window_text() {
    let mut host = create_host();
    let mut driver = drive(
        r#"[{"click": "ok", "at_seconds": 0.3}]"#,
        WindowEventClock::WindowText("Welcome back".to_owned()),
    );

    host.apply(&login_form(), 400).expect("the ops apply");
    driver.observe(&host);

    assert_eq!(driver.next_due(), Some(700));
}

#[test]
fn should_start_on_output() {
    let mut driver = drive(
        r#"[{"click": "ok"}]"#,
        WindowEventClock::Output("Ready".to_owned()),
    );

    driver.observe_output(Some("Loading"), 100);

    assert_eq!(driver.next_due(), None);

    driver.observe_output(Some("Loading\nReady"), 250);

    assert_eq!(driver.next_due(), Some(250));

    let mut host = open(&login_form());

    driver.perform_due(&mut host, 250);

    assert_eq!(
        driver.format().expect("a report"),
        "Window events, in seconds since the program started (`at_seconds` counts from the output \"Ready\", which \
         came at 0.25 s):\n  0.25 s click ok → performed (window 1)"
    );

    let mut first = drive(r#"[{"click": "ok"}]"#, WindowEventClock::FirstOutput);

    first.observe_output(None, 50);
    first.observe_scene(80);

    assert_eq!(first.next_due(), Some(80));
}

#[test]
fn should_perform_at_a_read() {
    let mut host = open(&login_form());
    let mut driver = drive(
        r#"[{"change": "mode", "value": 1, "at_wait": 2}]"#,
        WindowEventClock::Window,
    );

    assert!(!driver.read(&mut host, 1, 10));
    assert!(driver.read(&mut host, 2, 20));

    let events = host.update(20);

    assert_eq!(events[0].kind, GuiEventType::Change);
    assert_eq!(events[0].find_value("mode"), Some("1"));
    assert_eq!(driver.next_due(), None);
}

#[test]
fn should_report_events_that_never_came() {
    let mut driver = drive(
        r#"[{"click": "ok", "at_wait": 3}, {"close": true, "at_seconds": 1}]"#,
        WindowEventClock::Window,
    );
    let mut host = create_host();

    driver.read(&mut host, 1, 0);

    assert_eq!(
        driver.format().expect("a report"),
        "Window events:\n  click ok → not performed: the program read its window events once (at_wait 3)\n  close → \
         not performed: window 1 was never shown (window_events_from: window)"
    );
}
