use greybel_terminal_extension::{
    Batch, BatchError, Command, CommandBatch, CommandError, Compression, LineSequence, Point,
    Response, ResponseMinor, SceneModel, TerminalKey,
};
use serde_json::Value;

use crate::support::CommandFixture;

#[test]
fn should_write_and_read_the_shared_command_lines() {
    let mut fixture = CommandFixture::read();
    let mut lines = Vec::new();

    for batch in fixture.batches() {
        let commands: Vec<Command> = CommandFixture::decode_json(&batch["commands"]);
        let sequence = u32::try_from(batch["sequence"].as_u64().unwrap_or(0)).expect("a u32");
        let line = match batch["compression"]["level"].as_u64() {
            Some(level) => CommandBatch::new()
                .with_sequence(sequence)
                .with_compression(Compression::Deflate {
                    level: u8::try_from(level).expect("a level"),
                })
                .write(&commands),
            None => CommandBatch::new().with_sequence(sequence).write(&commands),
        };
        let read = CommandBatch::read_commands(&line)
            .expect("a command line")
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .expect("valid commands");

        assert_eq!(read, commands, "{}", batch["name"]);
        assert_eq!(
            CommandBatch::read_sequence(&line),
            Some(sequence),
            "{}",
            batch["name"]
        );
        lines.push(Value::from(line));
    }

    fixture.set_values("batches", "line", lines);

    let mut lines = Vec::new();

    for case in fixture.responses() {
        let response: Response = CommandFixture::decode_json(&case["response"]);
        let line = CommandBatch::write_response(&response);

        assert_eq!(CommandBatch::read_response(&line), Some(Ok(response)));
        assert_eq!(CommandBatch::read_commands(&format!("{line}x")), None);
        lines.push(Value::from(line));
    }

    fixture.set_values("responses", "line", lines);
    fixture.verify();
}

#[test]
fn should_read_back_every_number_field_written_as_any_small_value() {
    let fixture = CommandFixture::read();

    for value in [1, 77, 255] {
        for batch in fixture.batches() {
            let mut commands = batch["commands"].clone();

            CommandFixture::replace_numbers(&mut commands, value);

            let commands: Vec<Command> = CommandFixture::decode_json(&commands);
            let read = CommandBatch::read_commands(&CommandBatch::write_commands(&commands))
                .expect("a command line")
                .into_iter()
                .collect::<Result<Vec<_>, _>>()
                .expect("valid commands");

            assert_eq!(read, commands, "{} with {value}", batch["name"]);
        }
    }
}

#[test]
fn should_read_the_commands_before_an_invalid_encoding() {
    let mut fixture = CommandFixture::read();
    let mut messages = Vec::new();

    for case in fixture.invalid_lines() {
        let line = CommandFixture::create_line(case);
        let read = CommandBatch::read_commands(&line).expect("a command line");
        let target = usize::try_from(case["commands"].as_u64().expect("a count")).expect("small");

        assert_eq!(read.len(), target + 1, "{}", case["name"]);
        assert!(
            read[..target].iter().all(Result::is_ok),
            "{}: {read:?}",
            case["name"]
        );
        assert!(read[target].is_err(), "{}: {read:?}", case["name"]);
        messages.push(Value::from(CommandBatch::describe_read_failure(
            target,
            read[target].as_ref().expect_err("an error"),
        )));
    }

    fixture.set_values("invalid_lines", "error", messages);
    fixture.verify();
}

#[test]
fn should_read_valid_lines() {
    let fixture = CommandFixture::read();

    for case in fixture.valid_lines() {
        let commands: Vec<Command> = CommandFixture::decode_json(&case["commands"]);
        let line = CommandFixture::create_line(case);
        let read = CommandBatch::read_commands(&line)
            .expect("a command line")
            .into_iter()
            .collect::<Result<Vec<_>, _>>();

        assert_eq!(read, Ok(commands), "{}", case["name"]);
        assert_eq!(
            CommandBatch::read_sequence(&line).map(u64::from),
            case["sequence"].as_u64(),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn should_count_the_shared_missing_lines() {
    for case in CommandFixture::read().sequences() {
        let mut sequence = LineSequence::new();
        let mut counts = Vec::new();

        for event in case["events"].as_array().expect("events") {
            match event.as_str() {
                Some("hello") => sequence.start(),
                Some("end") => sequence.end(),
                Some(event) => panic!("unknown event {event}"),
                None => counts.push(Value::from(
                    sequence.read(u32::try_from(event.as_u64().expect("a number")).expect("a u32")),
                )),
            }
        }

        assert_eq!(&Value::from(counts), &case["missing"], "{}", case["name"]);
    }
}

#[test]
fn should_read_no_sequence_number_from_other_headers() {
    for line in [
        CommandBatch::write_response(&Response::Error {
            message: "a".to_owned(),
        }),
        Batch::write(0, &[0, 1], "27", ""),
        Batch::write(0, &[1, 0, 1, 2, 3], "", ""),
        "text".to_owned(),
    ] {
        assert_eq!(CommandBatch::read_sequence(&line), None, "{line:?}");
    }
}

#[test]
fn should_compress_a_batch_of_images_to_fewer_characters() {
    let commands = vec![Command::Image {
        image: 1,
        width: 64,
        height: 64,
        has_pivot: false,
        pivot: Point { x: 0.0, y: 0.0 },
        pixels: (0..4096).map(|index| u16::from(index % 64 < 32)).collect(),
    }];
    let plain = CommandBatch::write_commands(&commands);
    let deflate_line = CommandBatch::new()
        .with_compression(Compression::Deflate { level: 9 })
        .write(&commands);

    assert!(
        deflate_line.chars().count() * 10 < plain.chars().count(),
        "{} against {}",
        deflate_line.chars().count(),
        plain.chars().count()
    );
    assert_eq!(
        CommandBatch::read_commands(&deflate_line),
        Some(commands.into_iter().map(Ok).collect())
    );
}

#[test]
fn should_ignore_non_command_lines() {
    for line in CommandFixture::read().non_command_lines() {
        assert_eq!(CommandBatch::read_commands(line), None, "{line:?}");
        assert!(!CommandBatch::is_line(line));
    }
}

#[test]
fn should_write_a_header_the_numbers_and_the_strings() {
    let line = CommandBatch::new().with_sequence(3).write(&[
        Command::Fill {
            image: 1,
            area: greybel_terminal_extension::Area {
                x: -3,
                y: 4,
                width: 100,
                height: 16383,
            },
            color: 7,
        },
        Command::Title {
            text: "a|b".to_owned(),
        },
    ]);

    assert_eq!(line, "\u{1b}]gb;0,3,0,2|18,1,-3,4,100,16383,7,7,3|a|b\u{7}");
}

#[test]
fn should_name_the_failing_command() {
    let error = CommandError::MissingImage(3);

    assert_eq!(
        CommandBatch::describe_failure(12, Some(&Command::DestroyImage { image: 3 }), &error),
        "terminal extension: command 12 (destroy_image): there is no image 3"
    );
    assert_eq!(
        CommandBatch::describe_failure(0, None, &error),
        "terminal extension: command 0: there is no image 3"
    );
}

#[test]
fn should_record_the_newest_minor_of_the_schema() {
    let notes = include_str!("../../../../schemas/terminal-extension/.history/1.notes");
    let header = notes
        .lines()
        .filter_map(|line| line.strip_prefix("# 1."))
        .next_back()
        .expect("a version header");
    let minor: u16 = header
        .split_whitespace()
        .next()
        .and_then(|minor| minor.parse().ok())
        .expect("a minor");

    assert_eq!(CommandBatch::MINOR, minor);
}

#[test]
fn should_tell_the_requests_that_a_prompt_sends() {
    assert!(
        Command::Hello {
            request: 4,
            version: 1
        }
        .is_request()
    );
    assert!(
        Command::Commit {
            transaction: 2,
            command_count: 1
        }
        .is_request()
    );
    assert!(!Command::Show.is_request());
}

#[test]
fn should_refuse_a_batch_that_inflates_past_the_scene_memory_limit() {
    let deflate_data =
        miniz_oxide::deflate::compress_to_vec(&vec![0; SceneModel::MEMORY_LIMIT + 1], 9);
    let mut writer = typecast_termbase::TermbaseWriter::new();

    writer.write_packed_bytes(&deflate_data);

    assert_eq!(
        CommandBatch::read_commands(&format!(
            "{}0,1,1,1,{}||{}{}",
            Batch::PREFIX,
            deflate_data.len(),
            writer.buffer(),
            Batch::SUFFIX
        )),
        Some(vec![Err(BatchError::InflationLimit(
            SceneModel::MEMORY_LIMIT
        ))])
    );
}

#[test]
fn should_convert_the_shared_key_texts_both_ways() {
    let fixture = CommandFixture::read();

    for case in fixture.keys() {
        let text = case["text"].as_str().expect("a text");
        let code =
            TerminalKey(u16::try_from(case["code"].as_u64().expect("a code")).expect("a u16"));

        assert_eq!(TerminalKey::parse(text), Some(code), "{text:?}");
        assert_eq!(code.to_text().as_deref(), Some(text), "{text:?}");
    }

    for text in fixture.unknown_keys() {
        assert_eq!(TerminalKey::parse(text), None, "{text:?}");
    }

    assert_eq!(TerminalKey(29).to_text(), None);
    assert_eq!(TerminalKey(0x85).to_text(), None);
}

#[test]
fn should_give_every_command_the_variant_index_its_line_carries() {
    let fixture = CommandFixture::read();
    let commands: Vec<Command> = CommandFixture::decode_json(&fixture.batches()[0]["commands"]);

    for command in commands {
        let line = CommandBatch::write_commands(std::slice::from_ref(&command));
        let index = line
            .split(['|', ','])
            .nth(4)
            .and_then(|index| index.parse::<u32>().ok());

        assert_eq!(index, Some(command.index()), "{command:?}");
        assert_eq!(Command::find_name(command.index()), Some(command.name()));
    }
}

#[test]
fn should_respond_at_the_minor_of_the_programs_last_request_line() {
    let hello = |minor| Batch::write(minor, &[0, 0, 1], "0,1,1", "");
    let mut minor = ResponseMinor::new(1);
    let response = Response::Size {
        request: 1,
        width: 2,
        height: 3,
    };

    assert_eq!(minor.minor(), 1);

    minor.read_line(&hello(0));
    assert_eq!(minor.minor(), 0);
    assert_eq!(
        CommandBatch::write_response_at(&response, minor.minor()),
        "\u{1b}]gb;0,0,1|0,1,2,3|\u{7}"
    );

    for line in [
        hello(2),
        "text".to_owned(),
        "\u{1b}]gb;x,0,1||\u{7}".to_owned(),
    ] {
        minor.read_line(&line);
        assert_eq!(minor.minor(), 0, "{line:?}");
    }

    minor.read_line(&hello(1));
    assert_eq!(minor.minor(), 1);

    minor.read_line(&hello(0));
    minor.reset();
    assert_eq!(minor.minor(), 1);
    assert_eq!(CommandBatch::read_minor(&hello(7)), Some(7));
}

#[test]
fn should_read_a_line_up_to_the_newest_minor_of_the_terminal() {
    let line = Batch::write(1, &[0, 0, 1], "27", "");

    assert_eq!(
        CommandBatch::read_commands_up_to(&line, 1),
        Some(vec![Ok(Command::Show)])
    );
    assert_eq!(
        CommandBatch::read_commands_up_to(&line, 0),
        Some(vec![Err(BatchError::ExtensionMinor {
            minor: 1,
            newest: 0
        })])
    );
}
