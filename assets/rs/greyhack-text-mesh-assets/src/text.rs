use std::sync::LazyLock;

use text_mesh_core::TextAssetTable;

pub static TEXT_ASSETS: LazyLock<TextAssetTable> = LazyLock::new(|| {
    crate::bundle::SETUP
        .text_assets()
        .expect("the game's setup names its text assets")
});
