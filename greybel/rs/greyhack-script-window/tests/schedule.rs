use std::time::Duration;

use greyhack_script_window::{
    EventMoment, ScheduleError, WindowAction, WindowEvent, WindowEventClock, WindowSchedule,
};

#[test]
fn should_read_the_mcp_example_schedule() {
    let schedule = WindowSchedule::from_json(
        r#"[
            { "set": { "user": "bob", "pass": "secret" }, "at_seconds": 0.2 },
            { "click": "ok", "at_seconds": 0.5 },
            { "change": "remember", "value": 1 },
            { "submit": "search", "value": "nmap", "at_wait": 3 },
            { "close": true, "window": 2 }
        ]"#,
    );

    assert_eq!(
        schedule,
        Ok(WindowSchedule {
            events: vec![
                WindowEvent {
                    action: WindowAction::Set {
                        values: vec![
                            ("pass".to_owned(), "secret".to_owned()),
                            ("user".to_owned(), "bob".to_owned()),
                        ],
                    },
                    moment: EventMoment::After(Duration::from_millis(200)),
                    window: 1,
                },
                WindowEvent {
                    action: WindowAction::Click {
                        id: "ok".to_owned()
                    },
                    moment: EventMoment::After(Duration::from_millis(500)),
                    window: 1,
                },
                WindowEvent {
                    action: WindowAction::Change {
                        id: "remember".to_owned(),
                        value: Some("1".to_owned()),
                    },
                    moment: EventMoment::After(Duration::ZERO),
                    window: 1,
                },
                WindowEvent {
                    action: WindowAction::Submit {
                        id: "search".to_owned(),
                        value: Some("nmap".to_owned()),
                    },
                    moment: EventMoment::Read(3),
                    window: 1,
                },
                WindowEvent {
                    action: WindowAction::Close,
                    moment: EventMoment::After(Duration::ZERO),
                    window: 2,
                },
            ],
        })
    );
    assert!(schedule.is_ok_and(|schedule| schedule.has_reads()));
}

#[test]
fn should_write_flags_and_numbers_as_the_window_takes_them() {
    let schedule = WindowSchedule::from_json(
        r#"[{ "change": "c", "value": true }, { "change": "d", "value": 2.5 }, { "change": "e" }]"#,
    )
    .expect("a schedule");
    let values: Vec<_> = schedule
        .events
        .iter()
        .map(|event| match &event.action {
            WindowAction::Change { value, .. } => value.clone(),
            _ => None,
        })
        .collect();

    assert_eq!(values, [Some("1".to_owned()), Some("2.5".to_owned()), None]);
}

#[test]
fn should_name_the_entry_that_isnt_one_action_at_one_moment() {
    let cases = [
        (
            r#"[{ "click": "a" }, { "at_seconds": 1 }]"#,
            2,
            "needs exactly one of",
        ),
        (
            r#"[{ "click": "a", "submit": "b" }]"#,
            1,
            "needs exactly one of",
        ),
        (
            r#"[{ "click": "a", "at_seconds": 1, "at_wait": 2 }]"#,
            1,
            "has both",
        ),
        (r#"[{ "click": "a", "at_wait": 0 }]"#, 1, "counts from 1"),
        (r#"[{ "click": "a", "window": 0 }]"#, 1, "counts from 1"),
        (r#"[{ "click": "a", "at_seconds": -1 }]"#, 1, "isn't a time"),
        (r#"[{ "click": "a", "value": 1 }]"#, 1, "belongs to"),
        (r#"[{ "close": false }]"#, 1, "`close` is `true`"),
        (r#"[{ "tap": "a" }]"#, 0, "unknown field"),
        (r#"{ "click": "a" }"#, 0, "invalid type"),
    ];

    for (json, index, reason) in cases {
        let error = WindowSchedule::from_json(json).expect_err(json);

        assert_eq!(error.index, index, "{json}");
        assert!(error.reason.contains(reason), "{json}: {error}");
    }

    assert_eq!(
        ScheduleError {
            index: 2,
            reason: "has both `at_seconds` and `at_wait`".to_owned()
        }
        .to_string(),
        "window event 2 has both `at_seconds` and `at_wait`"
    );
}

#[test]
fn should_read_the_clocks_of_window_events_from() {
    let clocks: Vec<WindowEventClock> = serde_json::from_str(
        r#"["start", "first_output", {"output": "Ready"}, "window", {"window_text": "Ready"}]"#,
    )
    .expect("clocks");

    assert_eq!(
        clocks,
        [
            WindowEventClock::Start,
            WindowEventClock::FirstOutput,
            WindowEventClock::Output("Ready".to_owned()),
            WindowEventClock::Window,
            WindowEventClock::WindowText("Ready".to_owned()),
        ]
    );
    assert_eq!(WindowEventClock::default(), WindowEventClock::Window);
}

#[test]
fn should_describe_each_action() {
    let schedule = WindowSchedule::from_json(
        r#"[{ "set": { "a": "1", "b": "2" } }, { "click": "ok" }, { "change": "c", "value": 1 },
            { "submit": "s" }, { "close": true }]"#,
    )
    .expect("a schedule");
    let descriptions: Vec<String> = schedule.events.iter().map(ToString::to_string).collect();

    assert_eq!(
        descriptions,
        [
            "set a, b",
            "click ok",
            "change c to \"1\"",
            "submit s",
            "close"
        ]
    );
}
