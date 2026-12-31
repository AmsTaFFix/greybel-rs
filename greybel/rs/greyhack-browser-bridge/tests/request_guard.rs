use greyhack_browser_bridge::renderer::RequestGuard;

use crate::support::protection_head;

#[test]
fn should_place_the_policy_before_a_page_without_doctype() {
    assert_eq!(
        RequestGuard::protect("<p>text</p>"),
        format!("{}<p>text</p>", protection_head())
    );
}

#[test]
fn should_place_the_policy_after_the_doctype() {
    assert_eq!(
        RequestGuard::protect("<!doctype html><html></html>"),
        format!("<!doctype html>{}<html></html>", protection_head())
    );
}

#[test]
fn should_place_the_policy_after_comments_and_whitespace_before_the_doctype() {
    let html = "\u{feff}\n<!-- a -->  <!-- b --><!DOCTYPE html PUBLIC \"x\">\n<html></html>";

    assert_eq!(
        RequestGuard::protect(html),
        format!(
            "\u{feff}\n<!-- a -->  <!-- b --><!DOCTYPE html PUBLIC \"x\">{}\n<html></html>",
            protection_head()
        )
    );
}

#[test]
fn should_place_the_policy_first_when_a_comment_is_unclosed() {
    assert_eq!(
        RequestGuard::protect("<!-- open"),
        format!("{}<!-- open", protection_head())
    );
}

#[test]
fn should_place_the_policy_first_when_a_comment_precedes_content() {
    assert_eq!(
        RequestGuard::protect("<!-- c --><p>text</p>"),
        format!("{}<!-- c --><p>text</p>", protection_head())
    );
}

#[test]
fn should_allow_local_navigations() {
    for url in [
        "file:///asset/",
        "about:blank",
        "data:text/html,x",
        "blob:file:///id",
        "FILE:///asset/",
    ] {
        assert!(RequestGuard::allows_navigation(url), "{url}");
    }
}

#[test]
fn should_block_network_navigations() {
    for url in [
        "http://example.com/",
        "https://example.com/",
        "ws://example.com/",
        "ftp://example.com/",
        "//example.com/",
        "",
    ] {
        assert!(!RequestGuard::allows_navigation(url), "{url}");
    }
}

#[test]
fn should_block_requests_in_the_policy() {
    for directive in [
        "default-src 'none'",
        "connect-src 'none'",
        "frame-src 'none'",
        "form-action 'none'",
        "base-uri 'none'",
    ] {
        assert!(
            RequestGuard::CONTENT_SECURITY_POLICY.contains(directive),
            "{directive}"
        );
    }

    assert!(!RequestGuard::CONTENT_SECURITY_POLICY.contains("http"));
}
