use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;

use crate::support::fonts::{bake, folder};
use crate::support::is_updating;

/// `fonts/bake.json` and the pixels `fonts/bake.bin` inflates to are what the builder bakes; `UPDATE_REFERENCES=1`
/// writes them. The deflated bytes depend on flate2's backend (miniz_oxide, or zlib-rs once another crate in the build
/// enables it), so the test compares inflated pixels and keeps a `bake.bin` that inflates to them.
#[test]
fn should_hold_the_fonts_the_builder_bakes() {
    let (index, pixels) = bake();
    let read = |name: &str| std::fs::read(folder().join(name)).unwrap_or_default();
    let mut inflated = Vec::new();
    let is_pixels_current = DeflateDecoder::new(read("bake.bin").as_slice())
        .read_to_end(&mut inflated)
        .is_ok()
        && inflated == pixels;

    if is_updating() {
        std::fs::write(folder().join("bake.json"), &index).expect("the index writes");

        if !is_pixels_current {
            let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());

            encoder.write_all(&pixels).expect("the pixels deflate");
            std::fs::write(
                folder().join("bake.bin"),
                encoder.finish().expect("the pixels deflate"),
            )
            .expect("the pixels write");
        }

        return;
    }

    assert!(
        read("bake.json") == index.as_bytes() && is_pixels_current,
        "fonts/bake.* differ from a bake; run with UPDATE_REFERENCES=1"
    );
}
