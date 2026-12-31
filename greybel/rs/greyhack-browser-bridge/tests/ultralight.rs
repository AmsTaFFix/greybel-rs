//! Runs the bridge on a real Ultralight SDK: set `ULTRALIGHT_SDK` to an extracted SDK folder.

use std::time::{Duration, Instant};

use greyhack_browser_bridge::exports::{BrowserEventKind, BrowserKeyModifier, BrowserLoadStage};

use crate::support::{Browser, RequestCounter};

#[test]
fn should_block_every_network_request_of_a_page() {
    let counter = RequestCounter::start();
    let mut browser = Browser::start();
    let view = browser.create_view(400, 300);
    let html = include_str!("fixtures/requests.html").replace("SERVER", &counter.address);

    browser.show(view, &html);
    browser.poll_for(Duration::from_secs(2));
    browser.load_html(
        view,
        &format!(
            r#"<meta http-equiv="refresh" content="0; url={}">"#,
            counter.url("refresh")
        ),
    );
    browser.poll_for(Duration::from_secs(2));
    browser.evaluate_script(
        view,
        &format!(
            r#"document.open(); document.write("<img src='{}'>"); document.close();"#,
            counter.url("write")
        ),
    );
    browser.poll_for(Duration::from_secs(1));

    assert_eq!(counter.connections(), 0, "requests: {:?}", counter.lines());
    assert!(
        browser
            .events
            .iter()
            .any(|event| event.message.contains("blocked navigation")),
        "{:#?}",
        browser.events
    );
}

#[test]
fn should_reach_the_request_counter_without_the_browser() {
    let counter = RequestCounter::start();

    std::net::TcpStream::connect(&counter.address).expect("the counter accepts connections");
    std::thread::sleep(Duration::from_millis(200));

    assert_eq!(counter.connections(), 1);
}

#[test]
fn should_give_send_only_to_the_bootstrap() {
    let mut browser = Browser::start();
    let view = browser.create_view_with(
        200,
        100,
        "(function (send) {
            'use strict';
            document.addEventListener('mousedown', function () { send('button', 'Main'); });
        })",
    );

    browser.show(
        view,
        "<div style='height: 100px'>press</div><script>
            var names = Object.getOwnPropertyNames(window).filter(function (name) {
                return name === 'send' || name.indexOf('__ulb') === 0;
            });
            console.log('names ' + names.length + ' ' + typeof send);
        </script>",
    );
    browser.evaluate_script(view, "document.dispatchEvent(new MouseEvent('mousedown'))");
    browser.await_event(|event| event.kind == BrowserEventKind::Command);
    browser.click(view, 10, 10);
    browser.await_event(|event| event.kind == BrowserEventKind::Command && event.is_trusted);

    assert_eq!(
        browser.trusted_commands(),
        [
            (view, "button".to_owned(), "Main".to_owned(), false),
            (view, "button".to_owned(), "Main".to_owned(), true)
        ]
    );
    assert!(
        browser
            .events
            .iter()
            .any(|event| event.message == "names 0 undefined"),
        "{:#?}",
        browser.events
    );
}

#[test]
fn should_run_the_bootstrap_before_the_page_scripts() {
    let mut browser = Browser::start();
    let view = browser.create_view_with(
        200,
        100,
        "(function () { window.bootstrapComplete = true; })",
    );

    browser.show(
        view,
        "<script>console.log('bootstrapComplete ' + window.bootstrapComplete);</script>",
    );

    assert!(
        browser
            .events
            .iter()
            .any(|event| event.message == "bootstrapComplete true"),
        "{:#?}",
        browser.events
    );
}

#[test]
fn should_run_the_bootstrap_on_pages_without_scripts() {
    let mut browser = Browser::start();
    let view = browser.create_view_with(
        200,
        100,
        "(function (send) { document.addEventListener('mousedown', function () { send('button', 'Main'); }); })",
    );

    browser.show(view, "<div style='height: 100px'>no scripts</div>");
    browser.click(view, 10, 10);
    browser.await_event(|event| event.kind == BrowserEventKind::Command);

    assert_eq!(
        browser.trusted_commands(),
        [(view, "button".to_owned(), "Main".to_owned(), true)]
    );
}

#[test]
fn should_report_a_bootstrap_that_is_no_function() {
    let mut browser = Browser::start();
    let view = browser.create_view_with(200, 100, "42");

    browser.show(view, "<p>no bootstrap</p>");

    assert!(
        browser
            .events
            .iter()
            .any(|event| event.message.contains("the bootstrap is no function")),
        "{:#?}",
        browser.events
    );
}

#[test]
fn should_defer_scripts_until_dom_ready() {
    let mut browser = Browser::start();
    let view = browser.create_view(200, 100);

    browser.load_html(view, "<p id='text'>early</p>");
    browser.evaluate_script(
        view,
        "report('text', document.getElementById('text').textContent)",
    );
    browser.await_event(|event| event.kind == BrowserEventKind::Command);

    assert_eq!(
        browser.commands(),
        [(view, "text".to_owned(), "early".to_owned())]
    );
}

#[test]
fn should_report_the_load_stages_of_the_main_frame() {
    let mut browser = Browser::start();
    let view = browser.create_view(200, 100);

    browser.load_html(view, "<p>stages</p>");
    browser.await_load(view, BrowserLoadStage::Finish);

    let stages = browser
        .events
        .iter()
        .filter(|event| event.kind == BrowserEventKind::Load)
        .map(|event| event.stage)
        .collect::<Vec<_>>();

    assert_eq!(
        stages,
        [
            BrowserLoadStage::Begin,
            BrowserLoadStage::WindowObjectReady,
            BrowserLoadStage::DomReady,
            BrowserLoadStage::Finish
        ]
    );
}

#[test]
fn should_render_frames_from_the_bottom_row_up() {
    let mut browser = Browser::start();
    let view = browser.create_view(40, 20);

    browser.show(
        view,
        "<style>html, body { margin: 0; height: 100%; }</style>\
         <div style='height: 10px; background: #ff0000'></div>\
         <div style='height: 10px; background: #0000ff'></div>",
    );

    let frame = browser.await_frame(view);

    assert_eq!((frame.width, frame.height), (40, 20));
    assert_eq!(frame.pixel(5, 2), [0, 0, 255, 255], "red at the top");
    assert_eq!(frame.pixel(5, 17), [255, 0, 0, 255], "blue at the bottom");
}

#[test]
fn should_show_registered_images() {
    let mut browser = Browser::start();
    let view = browser.create_view(20, 20);
    let green = [0_u8, 255, 0, 255].repeat(4);

    assert!(browser.register_image("green", 2, 2, &green));
    browser.show(
        view,
        "<style>html, body { margin: 0; }</style><img src='green.imgsrc' style='width: 20px; height: 20px; display: block'>",
    );
    browser.poll_for(Duration::from_millis(300));

    let frame = browser.await_frame(view);

    assert_eq!(frame.pixel(10, 10), [0, 255, 0, 255]);
}

#[test]
fn should_not_serve_files_outside_the_resources() {
    let mut browser = Browser::start();
    let view = browser.create_view(200, 100);
    let secret = browser.folder().join("secret.html");

    std::fs::write(&secret, "<p>secret</p>").expect("the file is written");
    browser.show(view, "<p>files</p>");
    browser.evaluate_script(
        view,
        "var image = new Image();
             image.onload = function () { report('image', 'loaded'); };
             image.onerror = function () { report('image', 'failed'); };
             image.src = 'file:///secret.html';",
    );
    browser.await_event(|event| event.kind == BrowserEventKind::Command);

    assert_eq!(
        browser.commands(),
        [(view, "image".to_owned(), "failed".to_owned())]
    );
}

#[test]
fn should_restart_after_stop() {
    let mut browser = Browser::start();
    let first = browser.create_view(20, 20);

    browser.show(first, "<p>first</p>");
    drop(browser);

    let mut browser = Browser::start();
    let second = browser.create_view(20, 20);

    browser.show(second, "<p>second</p>");

    assert_ne!(first, 0);
}

#[test]
fn should_offer_no_peer_connections() {
    let mut browser = Browser::start();
    let view = browser.create_view(20, 20);

    browser.show(
        view,
        "<script>console.log('peer ' + typeof RTCPeerConnection + ' ' + typeof webkitRTCPeerConnection + ' ' + typeof WebTransport);</script>",
    );

    assert!(
        browser
            .events
            .iter()
            .any(|event| event.message == "peer undefined undefined undefined"),
        "{:#?}",
        browser.events
    );
}

#[test]
fn should_scroll_with_arrow_keys() {
    let mut browser = Browser::start();
    let view = browser.create_view(200, 100);

    browser.show(
        view,
        "<div style='height: 5000px'>tall</div><script>
                document.addEventListener('keydown', function (event) { report('key', event.key); });
            </script>",
    );
    browser.press_key(view, 0x28, 0);
    browser.poll_for(Duration::from_millis(500));
    browser.evaluate_script(view, "report('scroll', String(window.scrollY))");
    browser.await_event(|event| event.kind == BrowserEventKind::Command && event.name == "scroll");

    assert_eq!(
        browser.commands(),
        [
            (view, "key".to_owned(), "ArrowDown".to_owned()),
            (view, "scroll".to_owned(), "40".to_owned())
        ]
    );
}

#[test]
fn should_type_into_inputs() {
    let mut browser = Browser::start();
    let view = browser.create_view(200, 100);

    browser.show(view, "<input id='field' autofocus>");
    browser.evaluate_script(view, "document.getElementById('field').focus()");

    for character in "Hi ü".chars() {
        browser.type_character(view, character);
    }

    browser.press_key(view, 0x08, 0);
    browser.poll_for(Duration::from_millis(300));
    browser.evaluate_script(
        view,
        "report('value', document.getElementById('field').value)",
    );
    browser.await_event(|event| event.kind == BrowserEventKind::Command);

    assert_eq!(
        browser.commands(),
        [(view, "value".to_owned(), "Hi ".to_owned())]
    );
}

#[test]
fn should_select_all_with_the_shortcut() {
    let mut browser = Browser::start();
    let view = browser.create_view(200, 100);

    browser.show(view, "<p>select me</p>");
    browser.evaluate_script(view, "document.body.focus()");
    browser.press_key(view, 0x41, BrowserKeyModifier::Control as u32);
    browser.press_key(view, 0x41, BrowserKeyModifier::Meta as u32);
    browser.poll_for(Duration::from_millis(300));
    browser.evaluate_script(
        view,
        "report('selection', window.getSelection().toString().trim())",
    );
    browser.await_event(|event| event.kind == BrowserEventKind::Command);

    assert_eq!(
        browser.commands(),
        [(view, "selection".to_owned(), "select me".to_owned())]
    );
}

#[test]
fn should_block_eval() {
    let mut browser = Browser::start();
    let view = browser.create_view(200, 100);

    browser.show(
        view,
        "<script>
            try { eval('1'); report('eval', 'allowed'); } catch (error) { report('eval', 'blocked'); }
            try { new Function('return 1')(); report('function', 'allowed'); } catch (error) { report('function', 'blocked'); }
        </script>",
    );
    browser
        .await_event(|event| event.kind == BrowserEventKind::Command && event.name == "function");

    assert_eq!(
        browser.commands(),
        [
            (view, "eval".to_owned(), "blocked".to_owned()),
            (view, "function".to_owned(), "blocked".to_owned())
        ]
    );
}

#[test]
fn should_copy_only_with_a_write_operation() {
    let mut browser = Browser::start();
    let view = browser.create_view(200, 100);

    browser.show(
        view,
        "<p>copy me</p><script>
            document.addEventListener('mousedown', function () {
                document.execCommand('selectAll');
                report('click-copy', document.execCommand('copy'));
            });
            document.addEventListener('keydown', function (event) {
                if (event.key == 'a') {
                    document.execCommand('selectAll');
                    report('key-copy', document.execCommand('copy'));
                }
            });
        </script>",
    );
    browser.evaluate_script(
        view,
        "document.execCommand('selectAll'); report('script-copy', document.execCommand('copy'));",
    );
    browser.await_event(|event| event.kind == BrowserEventKind::Command);
    browser.click(view, 20, 20);
    browser
        .await_event(|event| event.kind == BrowserEventKind::Command && event.name == "click-copy");
    browser.press_key(view, 0x41, 0);
    browser
        .await_event(|event| event.kind == BrowserEventKind::Command && event.name == "key-copy");
    browser.press_key(view, 0x43, BrowserKeyModifier::Meta as u32);
    browser.poll_for(Duration::from_millis(300));

    assert!(
        browser
            .events
            .iter()
            .all(|event| { event.kind != BrowserEventKind::Clipboard })
    );

    browser.press_key_with_write_operation(view, 0x43, BrowserKeyModifier::Meta as u32, 42);
    browser.await_event(|event| event.kind == BrowserEventKind::Clipboard);

    let copies = browser
        .events
        .iter()
        .filter(|event| event.kind == BrowserEventKind::Clipboard)
        .map(|event| (event.text.trim().to_owned(), event.view, event.operation))
        .collect::<Vec<_>>();

    assert_eq!(
        browser.commands(),
        [
            (view, "script-copy".to_owned(), "false".to_owned()),
            (view, "click-copy".to_owned(), "true".to_owned()),
            (view, "key-copy".to_owned(), "true".to_owned())
        ]
    );
    assert_eq!(copies, [("copy me".to_owned(), view, 42)]);
}

#[test]
fn should_paste_only_the_clipboard_offered_with_the_shortcut() {
    let mut browser = Browser::start();
    let view = browser.create_view(200, 100);

    browser.show(view, "<input id='field'>");
    browser.evaluate_script(
        view,
        "var field = document.getElementById('field');
         field.focus();
         document.execCommand('paste');
         report('script', field.value);",
    );
    browser.await_event(|event| event.kind == BrowserEventKind::Command);
    browser.press_key_with_clipboard(
        view,
        0x56,
        BrowserKeyModifier::Control as u32,
        Some("pasted"),
    );
    browser.press_key_with_clipboard(view, 0x56, BrowserKeyModifier::Meta as u32, Some("pasted"));
    browser.poll_for(Duration::from_millis(300));
    browser.evaluate_script(
        view,
        "report('shortcut', document.getElementById('field').value)",
    );
    browser
        .await_event(|event| event.kind == BrowserEventKind::Command && event.name == "shortcut");

    assert_eq!(
        browser.commands(),
        [
            (view, "script".to_owned(), String::new()),
            (view, "shortcut".to_owned(), "pasted".to_owned())
        ]
    );
}

#[test]
fn should_kill_a_renderer_whose_page_never_returns() {
    let mut browser = Browser::start();
    let view = browser.create_view(200, 100);

    browser.show(view, "<p>busy</p>");
    browser.evaluate_script(view, "while (true) {}");
    browser.poll_for(Duration::from_millis(300));

    let stop_time = Instant::now();

    drop(browser);

    assert!(
        stop_time.elapsed() < Duration::from_secs(5),
        "stopping took {:?}",
        stop_time.elapsed()
    );

    let mut browser = Browser::start();
    let view = browser.create_view(20, 20);

    browser.show(view, "<p>again</p>");
}
