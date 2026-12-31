use greyhack_browser_bridge::exports::BrowserStartStatus;

use crate::support::PluginFolder;

#[test]
fn should_report_a_missing_renderer() {
    let folder = PluginFolder::create("no-renderer");

    assert_eq!(folder.start_browser(), BrowserStartStatus::ProcessFailure);
}

#[test]
fn should_report_missing_ultralight_libraries() {
    let folder = PluginFolder::create_with_renderer("no-ultralight");

    assert_eq!(folder.start_browser(), BrowserStartStatus::LibraryFailure);
}
