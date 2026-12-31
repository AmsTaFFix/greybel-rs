use std::collections::HashMap;
use std::sync::Mutex;

/// The newest rendered image of a view in Unity's layout: BGRA rows from the bottom up, without padding.
#[derive(Default)]
struct Frame {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    is_unread: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameCopy {
    NoNewFrame,
    NewFrame,
    /// The frame remains unread.
    SizeMismatch,
    UnknownView,
}

/// Frames from the connection thread for the game's main thread.
pub struct FrameTable {
    frames: Mutex<HashMap<u32, Frame>>,
}

impl FrameTable {
    pub fn new() -> Self {
        Self {
            frames: Mutex::new(HashMap::new()),
        }
    }

    pub fn insert(&self, view: u32) {
        self.lock().insert(view, Frame::default());
    }

    pub fn remove(&self, view: u32) {
        self.lock().remove(&view);
    }

    /// Ignores frames for unknown views.
    pub fn store(&self, view: u32, width: u32, height: u32, pixels: Vec<u8>) {
        let mut frames = self.lock();
        let Some(frame) = frames.get_mut(&view) else {
            return;
        };

        if pixels.len() != width as usize * height as usize * 4 {
            return;
        }

        frame.width = width;
        frame.height = height;
        frame.pixels = pixels;
        frame.is_unread = true;
    }

    pub fn clear(&self) {
        self.lock().clear();
    }

    /// Returns the frame's dimensions even when no pixels are copied.
    pub fn copy(
        &self,
        view: u32,
        destination: &mut [u8],
        width: u32,
        height: u32,
    ) -> (FrameCopy, u32, u32) {
        let mut frames = self.lock();
        let Some(frame) = frames.get_mut(&view) else {
            return (FrameCopy::UnknownView, 0, 0);
        };
        let size = (frame.width, frame.height);

        if !frame.is_unread {
            return (FrameCopy::NoNewFrame, size.0, size.1);
        }

        let target = destination.get_mut(..frame.pixels.len());
        let Some(target) = target.filter(|_| size == (width, height)) else {
            return (FrameCopy::SizeMismatch, size.0, size.1);
        };

        target.copy_from_slice(&frame.pixels);
        frame.is_unread = false;

        (FrameCopy::NewFrame, size.0, size.1)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u32, Frame>> {
        self.frames
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }
}

impl Default for FrameTable {
    fn default() -> Self {
        Self::new()
    }
}
