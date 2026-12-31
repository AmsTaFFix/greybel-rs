use vm::request::{GuestRequest, SyncRequest};

#[test]
fn should_omit_what_a_request_doesnt_use() {
    let request = GuestRequest {
        repository: r"C:\src\greybel-rs".to_owned(),
        log: r"\\Mac\Home\log".to_owned(),
        status: r"\\Mac\Home\status.json".to_owned(),
        sync: Some(SyncRequest {
            bundle: None,
            reference: "refs/vm/windows/snapshot".to_owned(),
            commit: "abc".to_owned(),
        }),
        command: vec!["cargo".to_owned(), "test".to_owned()],
        ..GuestRequest::default()
    };

    assert_eq!(
        serde_json::to_value(&request).expect("a serialized request"),
        serde_json::json!({
            "repository": r"C:\src\greybel-rs",
            "log": r"\\Mac\Home\log",
            "status": r"\\Mac\Home\status.json",
            "sync": { "reference": "refs/vm/windows/snapshot", "commit": "abc" },
            "command": ["cargo", "test"],
        })
    );
}
