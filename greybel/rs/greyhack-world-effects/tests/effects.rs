use std::cell::RefCell;
use std::rc::Rc;

use greyhack_world_effects::{EventQueue, WorkCompletion, WorkQueue};

use super::support::effects::{FirstEvent, SecondEvent};

#[test]
fn should_dispatch_events_in_publish_order_across_types() {
    let events = EventQueue::default();
    let order = Rc::new(RefCell::new(Vec::new()));

    events.subscribe({
        let order = order.clone();

        move |event: &FirstEvent| order.borrow_mut().push(event.0)
    });
    events.subscribe({
        let order = order.clone();

        move |event: &SecondEvent| order.borrow_mut().push(event.0)
    });

    events.publish(SecondEvent(2));
    events.publish(FirstEvent(1));
    events.publish(SecondEvent(3));
    events.dispatch();

    assert_eq!(*order.borrow(), [2, 1, 3]);
    assert!(events.is_empty());
}

#[test]
fn should_finish_and_cancel_typed_work_in_event_order() {
    let events = Rc::new(EventQueue::default());
    let works = WorkQueue::new(events.clone());
    let finished_work = works.start::<u32>();
    let cancelled_work = works.start::<u32>();
    let seen_values = Rc::new(RefCell::new(Vec::new()));

    events.subscribe({
        let seen_values = seen_values.clone();

        move |completion: &WorkCompletion| {
            let value = match completion.id {
                id if id == finished_work.id() => completion.take::<u32>().unwrap().unwrap(),
                id if id == cancelled_work.id() => {
                    assert!(completion.take::<u32>().unwrap().is_err());

                    0
                }
                _ => unreachable!(),
            };

            seen_values.borrow_mut().push(value);
        }
    });

    works.finish(finished_work.id(), 9_u32);
    works.cancel(cancelled_work.id());
    events.dispatch();

    assert_eq!(*seen_values.borrow(), [9, 0]);
}
