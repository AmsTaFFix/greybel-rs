use greybel_lsp::types::{self as lsp, Notification as _, Request as _};
use greybel_lsp::{Message, Server};
use serde_json::json;

use crate::support::{AnalysisLog, Client, create_change, create_uri};

const SHARED: &str = "print config\n";

/// `(version, messages)` of each publication for `shared.src`.
type Publications = Vec<(Option<i32>, Vec<String>)>;

/// `shared.src` belongs to `count` programs that define what it reads, to the small `test.src`, which doesn't, and to
/// the big `app.src`, which doesn't either.
fn start_with_programs(log: &AnalysisLog, count: usize) -> Client {
    let mut files: Vec<(String, String)> = (0..count)
        .map(|index| {
            (
                format!("program{index:02}.src"),
                "config = 1\n#include \"shared.src\"\n#include \"extra.src\"\n".to_owned(),
            )
        })
        .collect();

    for (path, text) in [
        ("shared.src", SHARED),
        ("extra.src", "print 1\n"),
        ("more.src", "print 2\n"),
        ("test.src", "#include \"shared.src\"\n"),
        (
            "app.src",
            "#include \"extra.src\"\n#include \"more.src\"\n#include \"shared.src\"\n",
        ),
    ] {
        files.push((path.to_owned(), text.to_owned()));
    }

    start_with_files(log, &files)
}

fn start_with_files(log: &AnalysisLog, files: &[(String, String)]) -> Client {
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let mut client = Client::new(&files);

    client.server = Server::with_database(log.create_database());
    client.version_support = true;
    client.initialize();

    client
}

fn create_open() -> Message {
    create_open_of("shared.src", SHARED)
}

fn create_open_of(path: &str, text: &str) -> Message {
    Message::Notification(greybel_lsp::Notification {
        method: lsp::DidOpenTextDocumentNotification::METHOD
            .as_str()
            .to_owned(),
        params: json!({ "textDocument": {
            "uri": create_uri(path), "languageId": "greyscript", "version": 1, "text": text
        } }),
    })
}

fn create_hover(client: &mut Client) -> Message {
    create_hover_in(client, "shared.src")
}

fn create_hover_in(client: &mut Client, path: &str) -> Message {
    let params = Client::create_position_params(path, 0, 1);

    client
        .create_request(lsp::HoverRequest::METHOD.as_str(), params)
        .1
}

fn publications(output: &[Message]) -> Publications {
    output
        .iter()
        .filter_map(|message| match message {
            Message::Notification(notification)
                if notification.is::<lsp::PublishDiagnosticsNotification>() =>
            {
                let params: lsp::PublishDiagnosticsParams =
                    serde_json::from_value(notification.params.clone()).expect("diagnostics");

                Some((
                    params.version,
                    params
                        .diagnostics
                        .into_iter()
                        .map(|diagnostic| match diagnostic.message {
                            lsp::Message::String(message) => message,
                            lsp::Message::MarkupContent(content) => content.value,
                        })
                        .collect(),
                ))
            }
            _ => None,
        })
        .collect()
}

fn has_response(output: &[Message]) -> bool {
    output
        .iter()
        .any(|message| matches!(message, Message::Response(_)))
}

/// The output of `process`, whose requests are answered.
fn process(client: &mut Client) -> Vec<Message> {
    let (requests, output): (Vec<Message>, Vec<Message>) = client
        .server
        .process()
        .into_iter()
        .partition(|message| matches!(message, Message::Request(_)));

    for request in requests {
        let reply = client.handle(request).expect("a reply");

        client.server.push(reply);
    }

    output
}

/// The output of `process` up to the first that `is_wanted`.
fn process_until(client: &mut Client, is_wanted: impl Fn(&[Message]) -> bool) -> Vec<Message> {
    while client.server.has_queued_messages() {
        let output = process(client);

        if is_wanted(&output) {
            return output;
        }
    }

    panic!("the server has no work left");
}

fn process_all(client: &mut Client) -> Publications {
    let mut all = Vec::new();

    while client.server.has_queued_messages() {
        all.extend(publications(&process(client)));
    }

    all
}

fn has_publication(output: &[Message]) -> bool {
    !publications(output).is_empty()
}

#[test]
fn should_publish_the_diagnostics_of_the_smallest_programs_first() {
    let mut client = start_with_programs(&AnalysisLog::default(), 50);

    client.server.push(create_open());

    let first = publications(&process_until(&mut client, has_publication));

    assert_eq!(first.len(), 1);
    assert!(first[0].1[0].contains("test.src"), "{first:?}");
    assert!(!first[0].1[0].contains("app.src"), "{first:?}");

    let rest = process_all(&mut client);

    assert_eq!(rest.len(), 1, "{rest:?}");
    assert!(rest[0].1[0].contains("app.src"), "{rest:?}");
    assert!(rest[0].1[0].contains("test.src"), "{rest:?}");
    assert!(
        first
            .iter()
            .chain(&rest)
            .all(|(version, _)| *version == Some(1)),
        "{rest:?}"
    );
}

#[test]
fn should_answer_a_request_between_the_steps_of_diagnostics() {
    for count in [20, 50] {
        let mut client = start_with_programs(&AnalysisLog::default(), count);

        client.server.push(create_open());
        process_until(&mut client, has_publication);

        let hover = create_hover(&mut client);

        client.server.push(hover);

        let output = process_until(&mut client, |output| !output.is_empty());

        assert!(has_response(&output), "{output:?}");
        assert!(!has_publication(&output), "{output:?}");
        assert_eq!(process_all(&mut client).len(), 1);
    }
}

#[test]
fn should_stop_a_step_of_diagnostics_for_a_request() {
    let log = AnalysisLog::default();
    let mut client = start_with_programs(&log, 20);

    client.server.push(create_open());
    process_until(&mut client, has_publication);

    let hover = create_hover(&mut client);

    log.interrupt(client.server.input_monitor(), hover.clone());

    let output = client.server.process();

    assert!(output.is_empty(), "{output:?}");

    client.server.push(hover);

    let output = process_until(&mut client, |output| !output.is_empty());

    assert!(has_response(&output), "{output:?}");
    assert_eq!(process_all(&mut client).len(), 1);
}

#[test]
fn should_publish_nothing_of_an_earlier_version_after_a_change() {
    let mut client = start_with_programs(&AnalysisLog::default(), 50);

    client.server.push(create_open());
    process_until(&mut client, has_publication);
    client.server.push(create_change(
        "shared.src",
        2,
        &json!([{ "text": "print other\n" }]),
    ));

    let rest = process_all(&mut client);

    assert!(!rest.is_empty());
    assert!(
        rest.iter().all(|(version, messages)| *version == Some(2)
            && messages.iter().all(|message| message.contains("other"))),
        "{rest:?}"
    );
}

#[test]
fn should_publish_each_version_to_a_client_that_reads_versions() {
    let mut client = start_with_programs(&AnalysisLog::default(), 2);

    client.server.push(create_open());

    let first = process_all(&mut client);

    client.server.push(create_change(
        "shared.src",
        2,
        &json!([{ "text": "print config\n\n" }]),
    ));

    let second = process_all(&mut client);

    assert_eq!(first.len(), 1);
    assert_eq!(second, [(Some(2), first[0].1.clone())]);

    client.server.push(create_hover(&mut Client::new(&[])));

    assert_eq!(process_all(&mut client), []);
}

const TOOL: &str = "Tool = {}
Tool.run = function()
  return config
end function
module.exports = Tool
";

/// `tool.src` is a module of 20 programs, the small ones first, whose own code `create_code` gives.
fn start_with_module(
    log: &AnalysisLog,
    text: &str,
    create_code: impl Fn(usize) -> String,
) -> Client {
    let mut files: Vec<(String, String)> = (0..20)
        .map(|index| {
            (
                format!("program{index:02}.src"),
                format!("#import Tool from \"./tool.src\"\n{}", create_code(index)),
            )
        })
        .collect();

    files.push(("tool.src".to_owned(), text.to_owned()));

    start_with_files(log, &files)
}

#[test]
fn should_check_an_imported_module_without_most_of_its_programs() {
    let log = AnalysisLog::default();
    let mut client = start_with_module(&log, TOOL, |index| {
        let definition = if index == 19 { "config = 1\n" } else { "" };

        format!("{definition}print Tool.run\n")
    });

    client.server.push(create_open_of("tool.src", TOOL));

    let all = process_all(&mut client);
    let (_, messages) = all.last().expect("a publication");

    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(!messages[0].contains("when run from"), "{messages:?}");
    assert_eq!(log.count(), 16);

    let hover = create_hover_in(&mut client, "program03.src");

    client.server.push(hover);
    assert!(has_response(&process_until(&mut client, has_response)));
    assert_eq!(log.count(), 16);

    client.server.push(create_change(
        "tool.src",
        2,
        &json!([{ "text": TOOL.replace("config", "1") }]),
    ));

    let all = process_all(&mut client);

    assert_eq!(all.last().expect("a publication").1, [""; 0]);
    assert_eq!(log.count(), 32);
}

#[test]
fn should_ask_all_programs_about_a_variable_that_the_first_ones_define() {
    let mut client = start_with_module(&AnalysisLog::default(), TOOL, |index| {
        let definition = if index < 18 { "config = 1\n" } else { "" };

        format!("{definition}print Tool.run\n")
    });

    client.server.push(create_open_of("tool.src", TOOL));

    let all = process_all(&mut client);
    let (_, messages) = all.last().expect("a publication");

    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("program18.src, "), "{messages:?}");
    assert!(!messages[0].contains("program17.src"), "{messages:?}");
}

#[test]
fn should_add_what_the_first_programs_find_in_an_imported_module() {
    const SHOP: &str = "Shop = {}
Shop.price = function()
  found = Shop.cost
  return found
end function
module.exports = Shop
";

    let mut files: Vec<(String, String)> = (0..20)
        .map(|index| {
            let code = match index {
                // Only these run the module that defines `cost`.
                0..3 => "#import Other from \"./other.src\"\n",
                // `found` of the module shadows this variable.
                5 => "found = 1\n",
                _ => "",
            };

            (
                format!("program{index:02}.src"),
                format!("#import Shop from \"./shop.src\"\n{code}print Shop.price\n"),
            )
        })
        .collect();

    files.push(("shop.src".to_owned(), SHOP.to_owned()));
    files.push((
        "other.src".to_owned(),
        "#import Shop from \"./shop.src\"\nShop.cost = 1\nmodule.exports = Shop\n".to_owned(),
    ));

    let log = AnalysisLog::default();
    let mut client = start_with_files(&log, &files);

    client.server.push(create_open_of("shop.src", SHOP));

    let all = process_all(&mut client);

    for (_, messages) in &all {
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(messages[0].contains("\"cost\""), "{messages:?}");
    }

    let (_, messages) = all.last().expect("a publication");

    assert!(messages[0].contains("program03.src, "), "{messages:?}");
    assert_eq!(log.count(), 16);
}
