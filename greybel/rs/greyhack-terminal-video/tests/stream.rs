use greyhack_terminal_text::{LineSplitRule, RgbaImage};
use greyhack_terminal_video::{Frame, FrameRenderer, StreamServer};

use crate::support::{create_frame, request, split_head};

#[tokio::test]
async fn should_stream_frames_until_the_feed_closes() {
    let renderer = FrameRenderer::new(LineSplitRule::Game, 200.0, 100.0);
    let (server, feed) = StreamServer::start(renderer, 0).await.expect("listens");
    let address = server.address();

    feed.publish(create_frame(0, "<color=red>hello</color>"));

    let png = tokio::spawn(request(address, "/frame.png"));
    let jpeg = tokio::spawn(request(address, "/stream.mjpeg"));
    let video = tokio::spawn(request(address, "/stream.y4m"));
    let missing = tokio::spawn(request(address, "/nothing"));

    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    drop(feed);

    let png = png.await.expect("a response");
    let jpeg = jpeg.await.expect("a response");
    let video = video.await.expect("a response");
    let missing = missing.await.expect("a response");
    let (png_head, png_body) = split_head(&png);
    let (jpeg_head, jpeg_body) = split_head(&jpeg);
    let (video_head, video_body) = split_head(&video);
    let frame_size = 200 * 100 * 3 / 2;

    assert_eq!(
        (
            png_head.starts_with("HTTP/1.1 200 OK\r\nContent-Type: image/png"),
            png_body.starts_with(b"\x89PNG\r\n\x1a\n"),
            jpeg_head.contains("multipart/x-mixed-replace; boundary=greybel-frame"),
            jpeg_body.windows(2).any(|bytes| bytes == [0xFF, 0xD8]),
            video_head.contains("video/x-yuv4mpeg"),
            video_body.starts_with(b"YUV4MPEG2 W200 H100 F10:1 Ip A1:1 C420jpeg\nFRAME\n"),
            (video_body.len() - 43) % (6 + frame_size),
            String::from_utf8_lossy(&missing).starts_with("HTTP/1.1 404 Not Found"),
        ),
        (true, true, true, true, true, true, 0, true)
    );
}

#[tokio::test]
async fn should_serve_frames_on_several_automatic_ports() {
    let renderer = FrameRenderer::new(LineSplitRule::Game, 200.0, 100.0);
    let mut servers = Vec::new();

    for _ in 0..8 {
        let (server, feed) = StreamServer::start(renderer, 0).await.expect("listens");

        assert_ne!(server.address().port(), 0);
        servers.push((server, feed));
    }

    for (server, _) in &servers {
        let response = request(server.address(), "/frame.png").await;
        let (head, body) = split_head(&response);

        assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
        assert!(body.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}

#[tokio::test]
async fn should_keep_a_drawn_image_over_later_text_frames() {
    let renderer = FrameRenderer::new(LineSplitRule::Game, 200.0, 100.0);
    let (server, feed) = StreamServer::start(renderer, 0).await.expect("listens");
    let red = [255, 0, 0, 255];

    feed.publish(Frame {
        image: Some(RgbaImage {
            width: 200,
            height: 100,
            rgba: red.repeat(200 * 100),
        }),
        ..create_frame(0, "")
    });
    feed.publish(create_frame(1, "text"));
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    let png = request(server.address(), "/frame.png").await;
    let (_, body) = split_head(&png);
    let mut reader = png::Decoder::new(std::io::Cursor::new(body))
        .read_info()
        .expect("a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a size")];

    reader.next_frame(&mut pixels).expect("pixels");
    drop(feed);

    assert_eq!(pixels[..3], red[..3]);
}
