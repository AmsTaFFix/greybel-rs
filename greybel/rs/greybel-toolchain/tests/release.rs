use greybel_toolchain::ReleaseManifest;

#[test]
fn should_read_the_feed_the_release_workflow_writes() {
    let text = r#"{"version":"3.2.0","tag":"greybel/v3.2.0","assets":{"x86_64-unknown-linux-gnu":{"url":"https://a/greybel.tar.gz","sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","size":1024}}}"#;
    let manifest = ReleaseManifest::read(text).expect("a release");

    assert_eq!(manifest.assets["x86_64-unknown-linux-gnu"].size, 1024);
    assert!(manifest.daemons.is_empty());
    assert!(manifest.to_json().contains(r#""size":1024"#));
}

#[test]
fn should_reject_a_checksum_that_is_not_sha_256() {
    let text =
        r#"{"version":"3.2.0","tag":"t","assets":{"a":{"url":"u","sha256":"ABC","size":1}}}"#;

    assert!(
        ReleaseManifest::read(text)
            .expect_err("no SHA-256")
            .to_string()
            .starts_with("`assets.a.sha256` at line 1, column")
    );
}
