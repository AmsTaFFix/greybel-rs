use greyhack_terminal_text::RgbaImage;
use greyhack_terminal_video::ContactSheet;

use crate::support::comparison::create_image;

#[test]
fn should_place_frames_in_rows_with_labels() {
    let cells: Vec<(String, RgbaImage)> = (1..=3)
        .map(|number| {
            (
                format!("#{number} 0.{number}0 s"),
                create_image(100, 60, [200, 200, 200, 255]),
            )
        })
        .collect();

    let sheet = ContactSheet::new(&cells).compose();
    let pixel = |x: u32, y: u32| {
        let offset = ((y * sheet.width + x) * 4) as usize;

        sheet.rgba[offset..offset + 4].to_vec()
    };

    assert_eq!(
        (sheet.width, sheet.height, pixel(60, 50), pixel(2, 2)),
        (224, 188, vec![200, 200, 200, 255], vec![16, 20, 24, 255])
    );
    assert_eq!(pixel(9, 9), vec![200, 200, 200, 255]);
    assert_ne!(pixel(9, 70), vec![200, 200, 200, 255]);
}
