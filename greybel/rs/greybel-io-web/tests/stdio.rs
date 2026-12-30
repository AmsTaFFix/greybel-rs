use std::io;
use std::rc::Rc;

use greybel_io::{
    DEFAULT_INTERVAL, Echo, Key, KeyPollResult, NullIo, PrintOptions, Screen, Stdin, Stdout,
};
use greybel_io_web::protocol::client::Program;
use greybel_io_web::protocol::provider::{Page, PollKey, ReadKey, ReadLine};
use greybel_io_web::{PageScreen, PageStdin, PageStdout};
use greybel_test_support::editor::io::{Recorder, create_line, print};
use greybel_test_support::editor::terminal::TerminalRecorder;
use greybel_test_support::future::poll_ready_output;
use greybel_test_support::memory::Memory;

#[test]
fn should_send_output_batches_to_the_page() {
    let (program, page, queue) = Memory::create_channel_pair::<Program, Page>();
    let terminal = TerminalRecorder::serve(&page);
    let batch = [create_line("hello")];

    PageScreen::new(&program).show(&batch);
    queue.deliver();
    assert_eq!(*terminal.batches.borrow(), [batch.to_vec()]);
}

#[test]
fn should_batch_output_by_the_driver_clock() {
    let (program, page, queue) = Memory::create_channel_pair::<Program, Page>();
    let terminal = TerminalRecorder::serve(&page);
    let stdout = PageStdout::new(PageScreen::new(&program), queue.scheduler().clone());

    stdout.print("a", PrintOptions::default());
    stdout.print("b", PrintOptions::default());
    queue.advance(DEFAULT_INTERVAL);
    stdout.print("c", PrintOptions::default());
    queue.deliver();

    let reference_batches = [
        vec![print("a", true, false)],
        vec![print("b", true, false), print("c", true, false)],
    ];

    assert_eq!(*terminal.batches.borrow(), reference_batches);
}

#[test]
fn should_read_lines_through_the_page() {
    let (program, page, queue) = Memory::create_channel_pair::<Program, Page>();

    page.handle(|read: ReadLine<'static>, response, _next| {
        response.respond(
            if read.echo == Echo::Masked {
                "secret"
            } else {
                "name"
            }
            .to_owned(),
        );
    });
    page.handle(|_: ReadKey<'static>, response, _next| response.respond(Key::Up));

    let stdin = PageStdin::new(&program, queue.scheduler().clone(), Rc::new(NullIo));
    let line = stdin.read_line("password: ", Echo::Masked);
    let _key = stdin.read_key("");

    queue.deliver();

    let line = poll_ready_output(line).ok();

    assert_eq!(line, Some("secret".to_owned()));
}

#[test]
fn should_read_keys_through_the_page() {
    let (program, page, queue) = Memory::create_channel_pair::<Program, Page>();

    page.handle(|read: ReadLine<'static>, response, _next| {
        response.respond(
            if read.echo == Echo::Masked {
                "secret"
            } else {
                "name"
            }
            .to_owned(),
        );
    });
    page.handle(|_: ReadKey<'static>, response, _next| response.respond(Key::Up));

    let stdin = PageStdin::new(&program, queue.scheduler().clone(), Rc::new(NullIo));
    let _line = stdin.read_line("password: ", Echo::Masked);
    let key = stdin.read_key("");

    queue.deliver();

    let key = poll_ready_output(key).ok();

    assert_eq!(key, Some(Key::Up));
}

#[test]
fn should_poll_keys_through_the_page() {
    let (program, page, queue) = Memory::create_channel_pair::<Program, Page>();
    let keys = std::cell::RefCell::new(vec![Key::Char('w')]);

    page.handle(move |_: PollKey, response, _next| {
        response.respond(KeyPollResult {
            key: keys.borrow_mut().pop(),
            presses: None,
            active_keys: None,
        });
    });

    let stdin = PageStdin::new(&program, queue.scheduler().clone(), Rc::new(NullIo));
    let first = stdin.try_read_key("");
    let second = stdin.try_read_key("");

    queue.deliver();

    assert_eq!(
        (
            poll_ready_output(first).ok(),
            poll_ready_output(second).ok()
        ),
        (Some(Some(Key::Char('w'))), Some(None))
    );
}

#[test]
fn should_poll_no_key_from_a_page_without_key_polling() {
    let (program, page, queue) = Memory::create_channel_pair::<Program, Page>();

    TerminalRecorder::serve(&page);

    let key = PageStdin::new(&program, queue.scheduler().clone(), Rc::new(NullIo)).try_read_key("");

    queue.deliver();

    assert_eq!(poll_ready_output(key).ok(), Some(None));
}

#[test]
fn should_interrupt_an_input_the_page_fails() {
    let (program, page, queue) = Memory::create_channel_pair::<Program, Page>();

    TerminalRecorder::serve(&page);

    let key = PageStdin::new(&program, queue.scheduler().clone(), Rc::new(NullIo)).read_key("");

    queue.deliver();

    let result = poll_ready_output(key);
    let error = result.expect_err("cancelled");

    assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    assert_eq!(error.to_string(), "the input was cancelled");
}

#[test]
fn should_show_queued_output_before_an_input() {
    let (program, _page, queue) = Memory::create_channel_pair::<Program, Page>();
    let stdout = Rc::new(Recorder::default());
    let stdin = PageStdin::new(
        &program,
        queue.scheduler().clone(),
        Rc::clone(&stdout) as Rc<dyn Stdout>,
    );
    let _line = stdin.read_line("", Echo::Visible);

    assert_eq!(stdout.calls(), ["flush"]);
    assert_eq!(queue.batches().len(), 1);
}
