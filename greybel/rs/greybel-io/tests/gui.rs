use std::collections::BTreeMap;
use std::future::Future;
use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use greybel_io::{GuiEvent, GuiEventKind, GuiInbox};

struct EventSample;

impl EventSample {
    fn click(id: &str) -> GuiEvent {
        GuiEvent {
            window: 1,
            id: Some(id.to_owned()),
            kind: GuiEventKind::Click,
            values: BTreeMap::new(),
        }
    }

    fn with_values(values: &[(String, String)]) -> GuiEvent {
        GuiEvent {
            values: values.iter().cloned().collect(),
            ..Self::click("b")
        }
    }

    fn poll<F: Future>(future: std::pin::Pin<&mut F>) -> Poll<F::Output> {
        future.poll(&mut Context::from_waker(Waker::noop()))
    }
}

#[test]
fn should_queue_16_events_and_drop_the_rest() {
    let inbox = GuiInbox::default();

    let accepted = (0..17)
        .filter(|index| inbox.push(EventSample::click(&index.to_string())))
        .count();

    assert_eq!(accepted, GuiInbox::CAPACITY);
    assert_eq!(inbox.try_next(), Some(EventSample::click("0")));
    assert_eq!(inbox.len(), 15);
}

#[test]
fn should_drop_events_outside_the_game_limits() {
    let inbox = GuiInbox::default();
    let long_id = EventSample::click(&"i".repeat(33));
    let long_value = EventSample::with_values(&[("v".to_owned(), "x".repeat(2001))]);
    let long_key = EventSample::with_values(&[("k".repeat(33), String::new())]);
    let too_many = EventSample::with_values(
        &(0..33)
            .map(|index| (index.to_string(), String::new()))
            .collect::<Vec<_>>(),
    );
    let too_long = EventSample::with_values(
        &(0..5)
            .map(|index| (index.to_string(), "x".repeat(1652)))
            .collect::<Vec<_>>(),
    );
    let at_limits = EventSample::with_values(
        &(0..4)
            .map(|index| (index.to_string(), "x".repeat(2000)))
            .chain([("4".to_owned(), "😀".repeat(128))])
            .collect::<Vec<_>>(),
    );

    let results = [long_id, long_value, long_key, too_many, too_long, at_limits]
        .map(|event| inbox.push(event));

    assert_eq!(results, [false, false, false, false, false, true]);
}

#[test]
fn should_wake_a_waiting_reader_and_end_it_on_close() {
    let inbox = Rc::new(GuiInbox::default());
    let mut first = pin!(inbox.next());

    let waiting = EventSample::poll(first.as_mut());

    inbox.push(EventSample::click("b"));

    let delivered = EventSample::poll(first.as_mut());
    let mut second = pin!(inbox.next());
    let result = EventSample::poll(second.as_mut());

    inbox.close();

    let ended = EventSample::poll(second.as_mut());

    assert_eq!(waiting, Poll::Pending);
    assert_eq!(delivered, Poll::Ready(Some(EventSample::click("b"))));
    assert_eq!(result, Poll::Pending);
    assert_eq!(ended, Poll::Ready(None));
    assert!(!inbox.push(EventSample::click("late")));
}
