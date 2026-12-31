use greyhack_terminal_text::RgbaImage;

pub fn create_image(width: u32, height: u32, color: [u8; 4]) -> RgbaImage {
    RgbaImage {
        width,
        height,
        rgba: color.repeat((width * height) as usize),
    }
}
