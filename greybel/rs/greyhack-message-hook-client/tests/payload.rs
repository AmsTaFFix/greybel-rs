use greyhack_message_hook_client::Payload;
use typedef_core::Bytes;

#[test]
fn should_round_trip_text() {
    let payload = Bytes::from_text("print 1\nöäü");
    let text = payload.decode_text();

    assert_eq!(text, "print 1\nöäü");
}

#[test]
fn should_use_the_games_raw_and_gzip_modes() {
    let raw = Bytes::from_text("short");

    assert_eq!(raw.0[0], 0);
    assert_eq!(raw.decode_text(), "short");

    let text = "a repetitive source line\n".repeat(100);
    let compressed_payload = Bytes::from_text(&text);

    assert_eq!(compressed_payload.0[0], 1);
    assert_eq!(compressed_payload.decode_text(), text);
}

#[test]
fn should_round_trip_json() {
    let payload = Bytes::from_json(&[1, 2, 3][..]);
    let json = payload.decode_json::<Vec<i32>>();

    assert_eq!(json, Some(vec![1, 2, 3]));
}

#[test]
fn should_read_a_broken_payload_as_empty_text() {
    let payload = Bytes(b"not gzip".to_vec());
    let text = payload.decode_text();

    assert_eq!(text, "");
}

#[test]
fn should_read_an_empty_payload_as_no_json() {
    let payload = Bytes::default();
    let json = payload.decode_json::<Vec<i32>>();

    assert_eq!(json, None);
}
