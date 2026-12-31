#[path = "support/transport.rs"]
mod support;

use support::{create_initialized_notification, frame_with_content_type};

use super::{MessageReader, MessageWriter};

#[test]
fn should_frame_a_written_message_with_its_length() {
    let message = create_initialized_notification();
    let mut written_bytes = Vec::new();

    MessageWriter::new(&mut written_bytes)
        .write(&message)
        .expect("writes");

    let text = String::from_utf8(written_bytes).expect("utf-8");

    assert!(text.starts_with("Content-Length: "), "{text}");
}

#[test]
fn should_read_a_framed_message_after_other_headers() {
    let message = create_initialized_notification();
    let input = frame_with_content_type(&message);
    let mut reader = MessageReader::new(&input[..]);
    let received_message = reader.read().expect("reads");

    assert_eq!(received_message, Some(message));
}

#[test]
fn should_read_nothing_after_the_last_message() {
    let input = frame_with_content_type(&create_initialized_notification());
    let mut reader = MessageReader::new(&input[..]);

    reader.read().expect("reads");

    let received_message = reader.read().expect("reads");

    assert_eq!(received_message, None);
}
