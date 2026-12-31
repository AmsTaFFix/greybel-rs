#![allow(dead_code)]

pub mod uniforms;

use std::path::Path;
use std::sync::LazyLock;

use text_mesh_test_support::meshes::MeshReference;
use text_mesh_test_support::reference::KnownDifference;
use text_mesh_webgl::SpriteSheet;

pub const KNOWN_DIFFERENCES: &[KnownDifference] = &[];

static SPRITES: LazyLock<SpriteSheet> = LazyLock::new(|| {
    SpriteSheet::from_asset(&text_mesh_test_support::setup().fonts.sprites)
        .expect("the test setup's sprite sheet")
});

pub fn create_reference() -> MeshReference<'static> {
    let setup = text_mesh_test_support::setup();

    MeshReference {
        fixtures: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"),
        setup: text_mesh_test_support::setup_file,
        terminal: setup.terminal(),
        fonts: &setup.fonts,
        sprites: &SPRITES,
    }
}
