//! Set `UPDATE_CS=1` to regenerate the plugin's `NativeMethods.g.cs`.

use std::path::Path;

use greybel_test_support::definition::protocols::create_csharp;

use crate::support::PluginFolder;

#[test]
fn should_generate_the_native_methods_for_the_plugin() {
    let folder = PluginFolder::create("csharp");
    let output = folder.path().join("NativeMethods.g.cs");

    csbindgen::Builder::default()
        .input_extern_file(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/exports/functions.rs"))
        .input_extern_file(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/exports/types.rs"))
        .csharp_dll_name("greyhack_browser_bridge")
        .csharp_namespace("GreyHackBrowser.Native")
        .csharp_class_name("NativeMethods")
        .csharp_class_accessibility("internal")
        .always_included_types([
            "BrowserMouseAction",
            "BrowserMouseButton",
            "BrowserScrollUnit",
            "BrowserKeyAction",
            "BrowserKeyModifier",
            "BrowserLogLevel",
            "BrowserMessageLevel",
        ])
        .generate_csharp_file(&output)
        .expect("the C# file is generated");

    create_csharp("greyhack-browser/src/native", "greyhack-browser-bridge").assert_up_to_date(
        "NativeMethods.g.cs",
        std::fs::read_to_string(&output).expect("the C# file is readable"),
    );
}
