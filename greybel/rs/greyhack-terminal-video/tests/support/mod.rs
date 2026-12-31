pub mod comparison;

use std::time::Duration;

use greybel_terminal_extension::RegionLayout;
use greyhack_terminal_video::{Frame, FrameLog};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub fn create_frame(milliseconds: u64, text: &str) -> Frame {
    Frame {
        time: Duration::from_millis(milliseconds),
        rich_lines: vec![text.to_owned()],
        units: text.len(),
        prints: 1,
        has_replace: false,
        replace_count: 0,
        show_count: 0,
        work_time: None,
        layout_time: None,
        image: None,
        region_layout: RegionLayout::default(),
    }
}

pub fn create_log(times: &[u64]) -> FrameLog {
    let mut log = FrameLog::default();

    for &time in times {
        log.record(create_frame(time, &format!("frame at {time}")));
    }

    log
}

pub async fn request(address: std::net::SocketAddr, path: &str) -> Vec<u8> {
    let mut stream = TcpStream::connect(address).await.expect("connects");
    let mut response = Vec::new();

    stream
        .write_all(format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes())
        .await
        .expect("writes");
    stream.read_to_end(&mut response).await.expect("reads");

    response
}

pub fn split_head(response: &[u8]) -> (String, Vec<u8>) {
    let end = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("a head");
    let head = String::from_utf8_lossy(&response[..end]).into_owned();
    let mut body = &response[end + 4..];

    if !head.contains("Transfer-Encoding: chunked") {
        return (head, body.to_vec());
    }

    let mut content = Vec::new();

    loop {
        let line_end = body
            .windows(2)
            .position(|window| window == b"\r\n")
            .expect("a chunk size");
        let size = usize::from_str_radix(&String::from_utf8_lossy(&body[..line_end]), 16)
            .expect("a hexadecimal size");

        if size == 0 {
            return (head, content);
        }

        content.extend_from_slice(&body[line_end + 2..line_end + 2 + size]);
        body = &body[line_end + 2 + size + 2..];
    }
}
