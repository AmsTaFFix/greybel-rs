use greybel_lsp::{Message, Notification};
use serde_json::json;

use super::super::MessageWriter;

pub(super) fn create_initialized_notification() -> Message {
    Message::Notification(Notification {
        method: "initialized".to_owned(),
        params: json!({}),
    })
}

pub(super) fn frame_with_content_type(message: &Message) -> Vec<u8> {
    let mut written_bytes = Vec::new();

    MessageWriter::new(&mut written_bytes)
        .write(message)
        .expect("writes");

    [
        b"content-type: application/vscode-jsonrpc; charset=utf-8\r\n".to_vec(),
        written_bytes,
    ]
    .concat()
}
