use std::sync::Arc;

use greyhack_terminal_text::RgbaImage;
use jpeg_encoder::{ColorType, Encoder};
use tokio::sync::watch;

use crate::yuv::YuvImage;
use crate::{Frame, FrameRenderer};

pub(super) struct FrameMedia {
    pub image: RgbaImage,
    pub jpeg: Vec<u8>,
    pub yuv: YuvImage,
}

#[derive(Clone)]
pub(super) struct FrameState {
    pub media: Arc<FrameMedia>,
    pub is_final: bool,
}

pub(super) struct FrameEncoder {
    pub renderer: FrameRenderer,
    pub frames: watch::Receiver<Option<Arc<Frame>>>,
    pub frame_state: watch::Sender<FrameState>,
}

impl FrameMedia {
    const JPEG_QUALITY: u8 = 85;

    pub(super) async fn encode(renderer: FrameRenderer, frame: &Frame) -> Self {
        let frame = frame.clone();

        tokio::task::spawn_blocking(move || Self::from_image(renderer.render_frame(&frame)))
            .await
            .expect("drawing a frame doesn't panic")
    }

    fn from_image(image: RgbaImage) -> Self {
        let mut jpeg = Vec::new();
        let width = u16::try_from(image.width).unwrap_or(u16::MAX);
        let height = u16::try_from(image.height).unwrap_or(u16::MAX);
        let _ = Encoder::new(&mut jpeg, Self::JPEG_QUALITY).encode(
            &image.rgba,
            width,
            height,
            ColorType::Rgba,
        );
        let yuv = YuvImage::from_rgba(&image);

        Self { image, jpeg, yuv }
    }
}

impl FrameEncoder {
    pub(super) async fn run(mut self) {
        let mut last_frame: Option<Arc<Frame>> = None;

        loop {
            let is_open = self.frames.changed().await.is_ok();
            let frame = self.frames.borrow_and_update().clone();

            if let Some(frame) = frame.filter(|frame| {
                last_frame
                    .as_ref()
                    .is_none_or(|last| !Arc::ptr_eq(last, frame))
            }) {
                let media = FrameMedia::encode(self.renderer, &frame).await;

                last_frame = Some(frame);
                self.frame_state.send_replace(FrameState {
                    media: Arc::new(media),
                    is_final: !is_open,
                });
            } else if !is_open {
                self.frame_state
                    .send_modify(|frame_state| frame_state.is_final = true);
            }

            if !is_open {
                return;
            }
        }
    }
}
