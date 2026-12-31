use std::sync::LazyLock;

use asset_bundle::Bundle;

pub(crate) static BUNDLE: LazyLock<Bundle> = LazyLock::new(|| {
    Bundle::read(include_bytes!("../assets.bundle")).expect("assets.bundle is a bundle")
});

pub(crate) fn text(name: &str) -> &'static str {
    BUNDLE
        .text(name)
        .unwrap_or_else(|| panic!("assets.bundle has no {name}"))
}
