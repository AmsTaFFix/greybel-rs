use greyhack_browser_bridge::{Asset, AssetFolder};

use crate::support::PluginFolder;

#[test]
fn should_name_registered_images_by_their_file_stem() {
    let folder = PluginFolder::create("image-sources");
    let assets = AssetFolder::new(folder.path().to_owned());

    assert_eq!(
        assets.resolve("asset/bank.imgsrc"),
        Some(Asset::ImageSource("bank".to_owned()))
    );
    assert_eq!(
        assets.resolve("/asset/bank.imgsrc"),
        Some(Asset::ImageSource("bank".to_owned()))
    );
    assert_eq!(
        assets.read("asset/bank.imgsrc"),
        Some(b"IMGSRC-V1\nbank".to_vec())
    );
    assert_eq!(assets.resolve(".imgsrc"), None);
}

#[test]
fn should_serve_existing_resources() {
    let folder = PluginFolder::create("resources");

    folder.write("resources/cacert.pem", "certificates");

    let assets = AssetFolder::new(folder.path().to_owned());

    assert_eq!(
        assets.read("resources/cacert.pem"),
        Some(b"certificates".to_vec())
    );
    assert_eq!(assets.resolve("resources/icudt67l.dat"), None);
}

#[test]
fn should_serve_nothing_outside_the_resources() {
    let folder = PluginFolder::create("outside");

    folder.write("resources/cacert.pem", "certificates");
    folder.write("secret.html", "<p>secret</p>");

    let assets = AssetFolder::new(folder.path().to_owned());

    for path in [
        "secret.html",
        "asset/secret.html",
        "resources/../secret.html",
        "resources",
        "../resources/cacert.pem",
    ] {
        assert_eq!(assets.resolve(path), None, "{path}");
    }
}

#[test]
fn should_name_mime_types_by_extension() {
    assert_eq!(AssetFolder::mime_type("asset/bank.IMGSRC"), "text/plain");
    assert_eq!(
        AssetFolder::mime_type("resources/cacert.pem"),
        "application/x-pem-file"
    );
    assert_eq!(
        AssetFolder::mime_type("resources/icudt67l.dat"),
        "application/octet-stream"
    );
}
