use std::path::PathBuf;

use greyhack_terminal_text::RgbaImage;
use greyhack_test_support_client::protocol::test_support::WindowImageReply;

pub struct WindowImage;

impl WindowImage {
    fn find_folder() -> Option<PathBuf> {
        let folder = PathBuf::from(std::env::var_os("GREYBEL_WINDOW_IMAGES")?);

        std::fs::create_dir_all(&folder).expect("the image folder");

        Some(folder)
    }

    pub fn save(name: &str, reply: &WindowImageReply) {
        if let Some(folder) = Self::find_folder() {
            std::fs::write(folder.join(format!("{name}.png")), &reply.png.0).expect("written");
        }
    }

    pub fn read_content(reply: &WindowImageReply) -> Vec<[u8; 4]> {
        let image = RgbaImage::decode_png(&reply.png.0).expect("a PNG");
        let area = &reply.content;

        (area.y..area.y + area.height)
            .flat_map(|y| (area.x..area.x + area.width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let offset = ((y * image.width + x) * 4) as usize;

                [
                    image.rgba[offset],
                    image.rgba[offset + 1],
                    image.rgba[offset + 2],
                    image.rgba[offset + 3],
                ]
            })
            .collect()
    }

    pub fn read_edge_pixel(reply: &WindowImageReply, right: u32, top: i32) -> [u8; 4] {
        let image = RgbaImage::decode_png(&reply.png.0).expect("a PNG");
        let x = image.width - 1 - right;
        let y = if top >= 0 {
            top.unsigned_abs()
        } else {
            image.height - top.unsigned_abs()
        };
        let offset = ((y * image.width + x) * 4) as usize;

        [
            image.rgba[offset],
            image.rgba[offset + 1],
            image.rgba[offset + 2],
            image.rgba[offset + 3],
        ]
    }

    pub fn count_differences(reply: &WindowImageReply, reference: &WindowImageReply) -> usize {
        Self::read_content(reply)
            .iter()
            .zip(Self::read_content(reference))
            .filter(|(pixel, reference_pixel)| **pixel != *reference_pixel)
            .count()
    }
}
