use std::time::Duration;

use clap::Args;
use greyhack_terminal_text::LineSplitRule;
use greyhack_terminal_video::{FrameFeed, FrameRenderer, StreamServer};

use crate::command::CommandRuntime;
use crate::report::Failure;

#[derive(Debug, Clone, Args)]
pub struct StreamOptions {
    /// Stream the terminal live over HTTP on 127.0.0.1 while the program runs: a page at `/`, Motion JPEG at
    /// `/stream.mjpeg` (browsers, VLC, OBS), YUV4MPEG2 at `/stream.y4m` (VLC, ffmpeg) and the latest frame at
    /// `/frame.png`. Takes a port; a free one when left out.
    #[arg(long, value_name = "PORT", num_args = 0..=1, default_missing_value = "0")]
    pub stream: Option<u16>,
}

impl StreamOptions {
    const FINISH_TIMEOUT: Duration = Duration::from_secs(5);
    const HEIGHT: f32 = 600.0;
    const WIDTH: f32 = 1000.0;

    pub fn start(
        &self,
        runtime: &CommandRuntime,
        split_rule: LineSplitRule,
    ) -> Result<Option<(StreamServer, FrameFeed)>, Failure> {
        let Some(port) = self.stream else {
            return Ok(None);
        };
        let renderer = FrameRenderer::new(split_rule, Self::WIDTH, Self::HEIGHT);
        let (server, feed) = runtime
            .block_on(StreamServer::start(renderer, port))
            .map_err(|error| {
                Failure::new(
                    "Stream failed",
                    format!("Can't listen on port {port}: {error}"),
                )
            })?;
        let url = server.url();

        eprintln!(
            "Streaming the terminal at {url}: Motion JPEG at {url}stream.mjpeg, YUV4MPEG2 at {url}stream.y4m."
        );

        Ok(Some((server, feed)))
    }

    pub fn finish(runtime: &CommandRuntime, server: Option<StreamServer>) {
        if let Some(server) = server {
            runtime.block_on(server.finish(Self::FINISH_TIMEOUT));
        }
    }
}
