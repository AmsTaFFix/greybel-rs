use greyhack_browser_bridge::bridge::EventQueue;

use crate::support::log;

#[test]
fn should_return_events_in_order() {
    let events = EventQueue::new();

    events.push(log(1));
    events.push(log(2));

    assert_eq!(events.pop(), Some(log(1)));
    assert_eq!(events.pop(), Some(log(2)));
    assert_eq!(events.pop(), None);
}

#[test]
fn should_drop_the_oldest_events_once_full() {
    let events = EventQueue::new();

    for index in 0..5000 {
        events.push(log(index));
    }

    assert_eq!(events.pop(), Some(log(5000 - 4096)));
}
