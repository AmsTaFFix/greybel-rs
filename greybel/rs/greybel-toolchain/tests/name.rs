use greybel_toolchain::ToolchainName;

#[test]
fn should_name_a_release_build_by_its_version() {
    assert_eq!(
        ToolchainName::from_build(Some("0.3.0"), Some("main"), None),
        "0.3.0"
    );
}

#[test]
fn should_name_another_build_by_its_branch() {
    assert_eq!(
        [
            ToolchainName::from_build(None, Some("main"), None),
            ToolchainName::from_build(None, Some("feature/x"), None),
            ToolchainName::from_build(None, Some("fix:ä b"), None),
            ToolchainName::from_build(None, Some("release-1.2_rc"), None),
        ],
        [
            "dev/main",
            "dev/feature-x",
            "dev/fix---b",
            "dev/release-1.2_rc"
        ]
    );
}

#[test]
fn should_name_a_detached_head_by_its_commit() {
    assert_eq!(
        ToolchainName::from_build(None, Some("HEAD"), Some("c64ab1b5b")),
        "dev/c64ab1b5b"
    );
}

#[test]
fn should_name_a_build_without_git_unknown() {
    assert_eq!(
        [
            ToolchainName::from_build(None, None, None),
            ToolchainName::from_build(None, Some("HEAD"), None),
        ],
        ["dev/unknown", "dev/unknown"]
    );
}

#[test]
fn should_name_this_build_after_its_checkout() {
    assert!(
        ToolchainName::is_development(ToolchainName::BUILD),
        "{}",
        ToolchainName::BUILD
    );
}

#[test]
fn should_accept_only_one_folder_below_dev_as_a_development_name() {
    assert_eq!(
        ["dev/main", "dev/", "dev/..", "dev/a/b", "0.3.0", "dev/a b"]
            .map(ToolchainName::is_development),
        [true, false, false, false, false, false]
    );
}
