use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_transform_code() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (uglified_text, is_error) = client
            .call(
                "transform",
                json!({ "code": "value = 1 // a comment\nprint(value)", "mode": "Uglify" }),
            )
            .await;

        assert!(!is_error, "{uglified_text}");
        assert!(!uglified_text.contains("comment"), "{uglified_text}");
        assert!(!uglified_text.contains("value"), "{uglified_text}");
    });
}
