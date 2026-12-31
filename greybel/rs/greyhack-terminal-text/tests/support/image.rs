use std::path::{Path, PathBuf};

use greyhack_terminal_text::{TerminalImage, TerminalView};
use serde::Deserialize;

pub const TOLERANCE: u8 = 8;

#[derive(Deserialize)]
pub struct CaptureSet {
    pub width: f32,
    pub cases: Vec<Capture>,
    #[serde(skip)]
    folder: PathBuf,
}

#[derive(Deserialize)]
pub struct Capture {
    pub source: String,
    pub image: String,
    pub height: u16,
}

impl CaptureSet {
    pub fn read() -> Self {
        let folder =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../greyhack-terminal-web/tests/fixtures");
        let json = std::fs::read_to_string(folder.join("tmp-meshes.json")).expect("the captures");
        let mut captures: Self = serde_json::from_str(&json).expect("the captures are JSON");

        captures.folder = folder.join("captures");

        captures
    }

    pub fn matching_share(&self, capture: &Capture) -> f64 {
        let mut view = TerminalView::new(self.width, f32::from(capture.height));

        view.set_text(&capture.source);

        let actual_image = TerminalImage::draw(&view, 1.0);
        let file = std::fs::File::open(self.folder.join(&capture.image)).expect("the capture");
        let mut reader = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .expect("a PNG");
        let mut pixels = vec![0; reader.output_buffer_size().expect("the PNG's size")];
        let info = reader.next_frame(&mut pixels).expect("the PNG's pixels");

        assert_eq!(
            (actual_image.width, actual_image.height),
            (info.width, info.height),
            "{}",
            capture.image
        );

        let channels = info.color_type.samples();
        let total = info.width * info.height;
        let match_count = (0..total as usize)
            .filter(|&pixel| {
                (0..3).all(|channel| {
                    actual_image.rgba[pixel * 4 + channel]
                        .abs_diff(pixels[pixel * channels + channel])
                        <= TOLERANCE
                })
            })
            .count();

        f64::from(u32::try_from(match_count).expect("a pixel count")) / f64::from(total)
    }
}
