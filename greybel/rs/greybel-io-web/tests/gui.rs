use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use greybel_io::{CensorMode, GuiEvent, GuiEventKind, GuiHost, GuiInbox, GuiOp};
use greybel_io_web::protocol::client::Program;
use greybel_io_web::protocol::provider::{self, Page};
use greybel_io_web::{PageGuiChannel, PageGuiServer};
use greybel_test_support::memory::Memory;

#[derive(Default)]
struct PageRecorder {
    flushes: RefCell<Vec<(Vec<GuiOp>, Vec<CensorMode>)>>,
    inbox: Rc<GuiInbox>,
}

impl GuiHost for PageRecorder {
    fn apply(&self, ops: Vec<GuiOp>, censor: &[CensorMode]) {
        self.flushes.borrow_mut().push((ops, censor.to_vec()));
    }

    fn inbox(&self) -> Rc<GuiInbox> {
        Rc::clone(&self.inbox)
    }
}

fn create_click(window: u32, id: &str) -> GuiEvent {
    GuiEvent {
        window,
        id: Some(id.to_owned()),
        kind: GuiEventKind::Click,
        values: BTreeMap::new(),
    }
}

#[test]
fn should_send_each_flush_to_the_page_with_its_streaming_modes() {
    let (program, page, queue) = Memory::create_channel_pair::<Program, Page>();
    let recorder = Rc::new(PageRecorder::default());
    let _server = PageGuiServer::serve(
        &page,
        queue.scheduler(),
        Rc::clone(&recorder) as Rc<dyn GuiHost>,
    );
    let gui = PageGuiChannel::new(&program).start();

    gui.apply(vec![GuiOp::ShowWindow { window: 1 }], &[]);
    gui.apply(
        vec![GuiOp::CloseWindow { window: 1 }],
        &[CensorMode::Url, CensorMode::Email],
    );
    queue.deliver();

    assert_eq!(
        *recorder.flushes.borrow(),
        [
            (vec![GuiOp::ShowWindow { window: 1 }], vec![]),
            (
                vec![GuiOp::CloseWindow { window: 1 }],
                vec![CensorMode::Url, CensorMode::Email]
            ),
        ]
    );
}

#[test]
fn should_take_the_pages_events_within_the_games_limits() {
    let (program, page, queue) = Memory::create_channel_pair::<Program, Page>();
    let inbox = PageGuiChannel::new(&program).start().inbox();
    let long_id = "x".repeat(33);

    for id in ["ok", long_id.as_str()] {
        let _ = page.send(&provider::GuiEvent {
            window: 1,
            id: Some(Cow::Borrowed(id)),
            kind: GuiEventKind::Click,
            values: BTreeMap::new(),
        });
    }

    queue.deliver();

    assert_eq!(inbox.try_next(), Some(create_click(1, "ok")));
    assert_eq!(inbox.try_next(), None);
}

#[test]
fn should_start_each_run_with_an_empty_inbox_and_close_the_previous_one() {
    let (program, page, queue) = Memory::create_channel_pair::<Program, Page>();
    let recorder = Rc::new(PageRecorder::default());
    let _server = PageGuiServer::serve(
        &page,
        queue.scheduler(),
        Rc::clone(&recorder) as Rc<dyn GuiHost>,
    );
    let channel = PageGuiChannel::new(&program);
    let first = channel.start().inbox();

    recorder.inbox.push(create_click(1, "first"));
    queue.deliver();

    let second = channel.start().inbox();

    recorder.inbox.push(create_click(1, "second"));
    queue.deliver();

    assert_eq!(first.try_next(), Some(create_click(1, "first")));
    assert!(!first.push(create_click(1, "late")));
    assert_eq!(second.try_next(), Some(create_click(1, "second")));
}

#[test]
fn should_end_the_forwarding_when_the_server_drops() {
    let (program, page, queue) = Memory::create_channel_pair::<Program, Page>();
    let recorder = Rc::new(PageRecorder::default());
    let server = PageGuiServer::serve(
        &page,
        queue.scheduler(),
        Rc::clone(&recorder) as Rc<dyn GuiHost>,
    );
    let inbox = PageGuiChannel::new(&program).start().inbox();

    drop(server);
    recorder.inbox.push(create_click(1, "ok"));
    queue.deliver();

    assert_eq!(inbox.try_next(), None);
}

#[test]
fn should_release_the_host_once_the_server_and_its_channel_drop() {
    let (_program, page, queue) = Memory::create_channel_pair::<Program, Page>();
    let recorder = Rc::new(PageRecorder::default());
    let server = PageGuiServer::serve(
        &page,
        queue.scheduler(),
        Rc::clone(&recorder) as Rc<dyn GuiHost>,
    );

    drop(server);
    drop(page);
    queue.deliver();

    assert_eq!(Rc::strong_count(&recorder), 1);
}
