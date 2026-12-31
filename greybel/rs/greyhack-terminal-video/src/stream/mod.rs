mod connection;
mod encoder;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use connection::Connection;
use encoder::{FrameEncoder, FrameMedia, FrameState};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet};

use crate::{Frame, FrameRenderer};

/// Dropping it ends the streams after the last frame.
#[derive(Clone)]
pub struct FrameFeed {
    sender: watch::Sender<Option<Arc<Frame>>>,
    has_image_frame: Arc<AtomicBool>,
}

/// A local HTTP server with the terminal as a live stream: `/stream.mjpeg` (Motion JPEG, for browsers, VLC and
/// OBS), `/stream.y4m` (YUV4MPEG2 at a fixed rate, for VLC and ffmpeg), `/frame.png` (the latest frame) and `/`, a
/// page that shows the Motion JPEG stream. Stops when dropped.
pub struct StreamServer {
    address: SocketAddr,
    encoder: JoinHandle<()>,
    accept: JoinHandle<JoinSet<()>>,
}

impl FrameFeed {
    /// Once a frame with an image arrives, such as one Grey Hack drew, frames drawn from text no longer replace it.
    pub fn publish(&self, frame: Frame) {
        let has_image = frame.image.is_some();

        if has_image {
            self.has_image_frame.store(true, Ordering::Relaxed);
        } else if self.has_image_frame.load(Ordering::Relaxed) {
            return;
        }

        self.sender.send_replace(Some(Arc::new(frame)));
    }
}

impl StreamServer {
    pub async fn start(renderer: FrameRenderer, port: u16) -> std::io::Result<(Self, FrameFeed)> {
        let listener = TcpListener::bind(("127.0.0.1", port)).await?;
        let address = listener.local_addr()?;
        let (sender, frames) = watch::channel(None);
        let initial_media = FrameMedia::encode(renderer, &Frame::default()).await;
        let (frame_state_sender, mut frame_state) = watch::channel(FrameState {
            media: Arc::new(initial_media),
            is_final: false,
        });
        let encoder = tokio::spawn(
            FrameEncoder {
                renderer,
                frames,
                frame_state: frame_state_sender,
            }
            .run(),
        );
        let accept = tokio::spawn(async move {
            let mut connections = JoinSet::new();

            while !frame_state.borrow().is_final {
                tokio::select! {
                    connection = listener.accept() => match connection {
                        Ok((stream, _)) => {
                            connections.spawn(Connection::new(stream, frame_state.clone()).serve());
                        }
                        Err(_) => break,
                    },
                    change = frame_state.changed() => if change.is_err() {
                        break;
                    },
                    Some(_) = connections.join_next(), if !connections.is_empty() => {}
                }
            }

            connections
        });

        Ok((
            Self {
                address,
                encoder,
                accept,
            },
            FrameFeed {
                sender,
                has_image_frame: Arc::default(),
            },
        ))
    }

    pub async fn finish(mut self, timeout: Duration) {
        let drain = async {
            let _ = (&mut self.encoder).await;

            if let Ok(mut connections) = (&mut self.accept).await {
                while connections.join_next().await.is_some() {}
            }
        };
        let _ = tokio::time::timeout(timeout, drain).await;
    }

    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn url(&self) -> String {
        format!("http://{}/", self.address)
    }
}

impl Drop for StreamServer {
    fn drop(&mut self) {
        self.encoder.abort();
        self.accept.abort();
    }
}
