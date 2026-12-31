use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_time_a_snippet_per_iteration() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (explicit, is_explicit_error) = client
            .call(
                "benchmark",
                json!({ "setup": "s = \"x\" * 100", "body": "c = s[i % 100]", "iterations": 5000 }),
            )
            .await;
        let (automatic, _) = client
            .call("benchmark", json!({ "body": "x = i * 2" }))
            .await;
        let (failure, is_failure) = client
            .call(
                "benchmark",
                json!({ "setup": "a = 1\nb = 2", "body": "x = a\ny = undefined_name + 1" }),
            )
            .await;
        let (range_error, is_range_error) = client
            .call("benchmark", json!({ "body": "x = 1", "iterations": 0 }))
            .await;

        assert!(!is_explicit_error, "{explicit}");
        assert!(
            explicit.starts_with("Benchmark: 5000 iterations; timed loop "),
            "{explicit}"
        );
        assert!(
            explicit.contains(" µs in the simulator, the empty loop's cost removed."),
            "{explicit}"
        );
        assert!(
            explicit.contains("\n  String building (31–51×): "),
            "{explicit}"
        );
        assert!(
            !automatic.starts_with("Benchmark: 1000 iterations"),
            "{automatic}"
        );
        assert!(is_failure, "{failure}");
        assert!(
            failure.starts_with(
                "The benchmark didn't finish, so nothing was measured.\nThe program failed: "
            ),
            "{failure}"
        );
        assert!(failure.contains("at `body` line 2"), "{failure}");
        assert!(
            failure.contains("[`body` line 2]\n  `body` line 2\n"),
            "{failure}"
        );
        assert!(!failure.contains("code.src"), "{failure}");
        assert!(is_range_error, "{range_error}");
        assert_eq!(range_error, "`iterations` takes from 1 to 10000000.");
    });
}
