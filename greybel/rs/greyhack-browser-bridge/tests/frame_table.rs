use greyhack_browser_bridge::bridge::{FrameCopy, FrameTable};

#[test]
fn should_drop_frames_whose_size_differs_from_their_pixels() {
    let frames = FrameTable::new();
    let mut destination = [0_u8; 8];

    frames.insert(1);
    frames.store(1, 1, 2, vec![1, 2, 3, 4]);

    assert_eq!(
        frames.copy(1, &mut destination, 1, 2),
        (FrameCopy::NoNewFrame, 0, 0)
    );
}

#[test]
fn should_copy_each_frame_once() {
    let frames = FrameTable::new();
    let mut destination = [0_u8; 4];

    frames.insert(1);
    frames.store(1, 1, 1, vec![1, 2, 3, 4]);
    frames.copy(1, &mut destination, 1, 1);

    assert_eq!(
        frames.copy(1, &mut destination, 1, 1),
        (FrameCopy::NoNewFrame, 1, 1)
    );
}

#[test]
fn should_report_the_size_on_a_size_mismatch() {
    let frames = FrameTable::new();
    let mut small = [0_u8; 4];
    let mut transposed = [0_u8; 16];
    let mut fitting = [0_u8; 16];

    frames.insert(1);
    frames.store(1, 4, 1, vec![7; 16]);

    assert_eq!(
        frames.copy(1, &mut small, 1, 1),
        (FrameCopy::SizeMismatch, 4, 1)
    );
    assert_eq!(
        frames.copy(1, &mut transposed, 1, 4),
        (FrameCopy::SizeMismatch, 4, 1)
    );
    assert_eq!(
        frames.copy(1, &mut fitting, 4, 1),
        (FrameCopy::NewFrame, 4, 1)
    );
    assert_eq!(fitting, [7; 16]);
}

#[test]
fn should_report_unknown_views() {
    let frames = FrameTable::new();

    frames.insert(1);
    frames.remove(1);

    assert_eq!(
        frames.copy(1, &mut [], 0, 0),
        (FrameCopy::UnknownView, 0, 0)
    );
    assert_eq!(
        frames.copy(2, &mut [], 0, 0),
        (FrameCopy::UnknownView, 0, 0)
    );
}

#[test]
fn should_render_nothing_before_the_first_frame() {
    let frames = FrameTable::new();

    frames.insert(1);

    assert_eq!(frames.copy(1, &mut [], 0, 0), (FrameCopy::NoNewFrame, 0, 0));
}
