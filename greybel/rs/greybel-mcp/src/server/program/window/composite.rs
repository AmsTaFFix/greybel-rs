use greyhack_terminal_text::RgbaImage;

/// Every frame uses the same window column so the selection retains one size.
pub struct WindowComposite {
    width: u32,
    height: u32,
}

impl WindowComposite {
    const BACKGROUND: [u8; 4] = [16, 20, 24, 255];
    const GAP: u32 = 8;

    pub fn new<'a>(windows: impl IntoIterator<Item = &'a RgbaImage>) -> Option<Self> {
        windows
            .into_iter()
            .map(|image| (image.width, image.height))
            .reduce(|(width, height), (other_width, other_height)| {
                (width.max(other_width), height.max(other_height))
            })
            .map(|(width, height)| Self { width, height })
    }

    pub fn place(
        composite: Option<&Self>,
        terminal: RgbaImage,
        window: Option<&RgbaImage>,
    ) -> RgbaImage {
        match composite {
            Some(composite) => composite.compose(&terminal, window),
            None => terminal,
        }
    }

    pub fn compose(&self, terminal: &RgbaImage, window: Option<&RgbaImage>) -> RgbaImage {
        let width = terminal.width + Self::GAP + self.width;
        let height = terminal.height.max(self.height);
        let mut image = RgbaImage {
            width,
            height,
            rgba: Self::BACKGROUND.repeat(width as usize * height as usize),
        };

        Self::blit(&mut image, terminal, 0);

        if let Some(window) = window {
            Self::blit(&mut image, window, terminal.width + Self::GAP);
        }

        image
    }

    fn blit(target: &mut RgbaImage, source: &RgbaImage, left: u32) {
        for row in 0..source.height.min(target.height) {
            for column in 0..source.width {
                let x = left + column;

                if x >= target.width {
                    break;
                }

                let from = ((row * source.width + column) * 4) as usize;
                let to = ((row * target.width + x) * 4) as usize;
                let alpha = u32::from(source.rgba[from + 3]);

                for channel in 0..3 {
                    let over = u32::from(source.rgba[from + channel]);
                    let under = u32::from(target.rgba[to + channel]);

                    target.rgba[to + channel] =
                        u8::try_from((over * alpha + under * (255 - alpha)) / 255).unwrap_or(255);
                }

                target.rgba[to + 3] = 255;
            }
        }
    }
}
