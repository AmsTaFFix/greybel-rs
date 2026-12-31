use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::watch;

use super::encoder::FrameState;

pub(super) struct Connection {
    stream: TcpStream,
    frame_state: watch::Receiver<FrameState>,
}

impl Connection {
    const BOUNDARY: &str = "greybel-frame";
    const HEAD_LIMIT: usize = 8192;
    /// Motion JPEG resends the latest frame this often, so players that wait for frames continue to show it.
    const JPEG_REPEAT: Duration = Duration::from_secs(1);
    const PAGE: &str = "<!doctype html><html><head><meta charset=\"utf-8\"><title>Greybel terminal</title>\
        <style>body{margin:0;background:#101418;display:grid;place-items:center;min-height:100vh}\
        img{max-width:100vw;max-height:100vh}</style></head>\
        <body><img src=\"/stream.mjpeg\" alt=\"Grey Hack terminal\"></body></html>";
    const Y4M_RATE: u32 = 10;

    pub(super) const fn new(stream: TcpStream, frame_state: watch::Receiver<FrameState>) -> Self {
        Self {
            stream,
            frame_state,
        }
    }

    pub(super) async fn serve(mut self) {
        let Some(path) = self.read_path().await else {
            return;
        };
        let _ = match path.as_str() {
            "/" => self.send_page().await,
            "/frame.png" => self.send_png().await,
            "/stream.mjpeg" => self.stream_jpeg().await,
            "/stream.y4m" => self.stream_y4m().await,
            _ => {
                self.send_head("404 Not Found", "text/plain; charset=utf-8")
                    .await
            }
        };
    }

    async fn read_path(&mut self) -> Option<String> {
        let mut head = Vec::new();
        let mut buffer = [0; 1024];

        while !head.windows(4).any(|window| window == b"\r\n\r\n") {
            let count = self.stream.read(&mut buffer).await.ok()?;

            if count == 0 || head.len() > Self::HEAD_LIMIT {
                return None;
            }

            head.extend_from_slice(&buffer[..count]);
        }

        let line = String::from_utf8_lossy(&head);
        let mut parts = line.lines().next()?.split(' ');

        (parts.next()? == "GET").then_some(())?;

        parts
            .next()
            .map(|target| target.split('?').next().unwrap_or(target).to_owned())
    }

    async fn send_head(&mut self, status: &str, content_type: &str) -> std::io::Result<()> {
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nCache-Control: no-cache, no-store\r\nConnection: \
             close\r\n\r\n"
        );

        self.stream.write_all(head.as_bytes()).await
    }

    /// Streams use chunked transfer encoding, so clients see where they end instead of a dropped connection.
    async fn send_stream_head(&mut self, content_type: &str) -> std::io::Result<()> {
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nCache-Control: no-cache, no-store\r\nConnection: \
             close\r\nTransfer-Encoding: chunked\r\n\r\n"
        );

        self.stream.write_all(head.as_bytes()).await
    }

    async fn send_chunk(&mut self, parts: &[&[u8]]) -> std::io::Result<()> {
        let length: usize = parts.iter().map(|part| part.len()).sum();

        self.stream
            .write_all(format!("{length:X}\r\n").as_bytes())
            .await?;

        for part in parts {
            self.stream.write_all(part).await?;
        }

        self.stream.write_all(b"\r\n").await
    }

    async fn end_stream(&mut self) -> std::io::Result<()> {
        self.stream.write_all(b"0\r\n\r\n").await?;

        self.stream.shutdown().await
    }

    async fn send_page(&mut self) -> std::io::Result<()> {
        self.send_head("200 OK", "text/html; charset=utf-8").await?;

        self.stream.write_all(Self::PAGE.as_bytes()).await
    }

    async fn send_png(&mut self) -> std::io::Result<()> {
        let png = self.frame_state.borrow().media.image.encode_png();

        self.send_head("200 OK", "image/png").await?;

        self.stream.write_all(&png).await
    }

    async fn stream_jpeg(&mut self) -> std::io::Result<()> {
        self.send_stream_head(&format!(
            "multipart/x-mixed-replace; boundary={}",
            Self::BOUNDARY
        ))
        .await?;

        loop {
            let frame_state = self.frame_state.borrow_and_update().clone();
            let jpeg = &frame_state.media.jpeg;
            let part = format!(
                "--{}\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                Self::BOUNDARY,
                jpeg.len()
            );

            self.send_chunk(&[part.as_bytes(), jpeg, b"\r\n"]).await?;

            if frame_state.is_final {
                return self.end_stream().await;
            }

            if let Ok(Err(_)) =
                tokio::time::timeout(Self::JPEG_REPEAT, self.frame_state.changed()).await
            {
                return self.end_stream().await;
            }
        }
    }

    async fn stream_y4m(&mut self) -> std::io::Result<()> {
        let (width, height) = {
            let frame_state = self.frame_state.borrow();

            (frame_state.media.yuv.width, frame_state.media.yuv.height)
        };
        let mut ticks = tokio::time::interval(Duration::from_secs(1) / Self::Y4M_RATE);

        self.send_stream_head("video/x-yuv4mpeg").await?;
        self.send_chunk(&[format!(
            "YUV4MPEG2 W{width} H{height} F{}:1 Ip A1:1 C420jpeg\n",
            Self::Y4M_RATE
        )
        .as_bytes()])
            .await?;

        loop {
            ticks.tick().await;

            let frame_state = self.frame_state.borrow().clone();

            self.send_chunk(&[b"FRAME\n", &frame_state.media.yuv.planes])
                .await?;

            if frame_state.is_final || self.frame_state.has_changed().is_err() {
                return self.end_stream().await;
            }
        }
    }
}
