use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use greybel_io::{CensorMode, GuiHost, GuiInbox, GuiOp};

use super::Gui;

#[derive(Default)]
struct RecorderHost {
    flushes: RefCell<Vec<Vec<GuiOp>>>,
    inbox: Rc<GuiInbox>,
}

impl GuiHost for RecorderHost {
    fn apply(&self, ops: Vec<GuiOp>, _censor: &[CensorMode]) {
        self.flushes.borrow_mut().push(ops);
    }

    fn inbox(&self) -> Rc<GuiInbox> {
        Rc::clone(&self.inbox)
    }
}

struct Fixture {
    gui: Gui,
    host: Rc<RecorderHost>,
}

impl Fixture {
    fn new() -> Self {
        let gui = Gui::new();
        let host = Rc::new(RecorderHost::default());

        gui.set_host(Rc::clone(&host) as Rc<dyn GuiHost>);

        Self { gui, host }
    }

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn open_window(&self) -> u64 {
        self.gui
            .state()
            .create_window("T".to_owned(), (400, 300), "app".to_owned(), 0)
            .expect("no window is open")
    }
}

#[test]
fn should_space_flushes_200_ms_apart_only_with_a_nonempty_op_queue() {
    let fixture = Fixture::new();
    let window = fixture.open_window();

    let first_flush_wait = fixture.gui.flush(Fixture::ms(1000));
    let idle_pause = fixture.gui.find_flush_pause(Fixture::ms(1050));

    fixture.gui.state().show_window(window);

    let pause = fixture.gui.find_flush_pause(Fixture::ms(1050));
    let second_flush_wait = fixture.gui.flush(Fixture::ms(1050));
    let third_flush_wait = fixture.gui.flush(Fixture::ms(1200));

    assert!(!first_flush_wait);
    assert_eq!(idle_pause, None);
    assert_eq!(pause, Some(Fixture::ms(150)));
    assert!(second_flush_wait);
    assert!(!third_flush_wait);
    assert_eq!(fixture.host.flushes.borrow().len(), 2);
}

#[test]
fn should_space_creates_a_second_apart() {
    let fixture = Fixture::new();

    let first = fixture.gui.find_create_pause(Fixture::ms(0));

    fixture.gui.restart_create(Fixture::ms(0));

    let second = fixture.gui.find_create_pause(Fixture::ms(400));
    let late = fixture.gui.find_create_pause(Fixture::ms(1000));

    assert_eq!((first, second, late), (None, Some(Fixture::ms(600)), None));
}

#[test]
fn should_delay_the_65th_widget_within_a_second() {
    let fixture = Fixture::new();

    for index in 0..64 {
        assert_eq!(fixture.gui.take_widget_pause(Fixture::ms(index)), None);

        fixture.gui.record_widget(Fixture::ms(index));
    }

    let pause = fixture.gui.take_widget_pause(Fixture::ms(100));

    fixture.gui.record_widget(Fixture::ms(1000));

    let next = fixture.gui.take_widget_pause(Fixture::ms(1000));

    assert_eq!(pause, Some(Fixture::ms(900)));
    assert_eq!(next, Some(Fixture::ms(1)));
}

#[test]
fn should_poll_the_page_at_most_every_100_ms() {
    let fixture = Fixture::new();

    let first = fixture.gui.can_poll(Fixture::ms(0));

    fixture.gui.restart_poll(Fixture::ms(0));

    let early = fixture.gui.can_poll(Fixture::ms(99));
    let due = fixture.gui.can_poll(Fixture::ms(100));

    assert_eq!((first, early, due), (true, false, true));
}
