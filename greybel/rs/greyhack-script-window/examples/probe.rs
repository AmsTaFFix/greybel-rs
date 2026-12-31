use greyhack_script_window::RgbaImage;

/// `probe <a.png> <b.png> x,y …`: the pixels of both images at each point.
/// `probe <a.png> <b.png> crop x y w h scale <out.png>`: the region of both, enlarged, side by side.
fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let read = |path: &str| {
        RgbaImage::decode_png(&std::fs::read(path).expect("the image")).expect("a PNG")
    };
    let (first, second) = (read(&arguments[0]), read(&arguments[1]));
    let pixel = |image: &RgbaImage, x: u32, y: u32| {
        let index = ((y * image.width + x) * 4) as usize;

        image.rgba.get(index..index + 4).map(<[u8]>::to_vec)
    };

    if arguments[2] == "crop" {
        let parse_argument = |index: usize| arguments[index].parse::<u32>().expect("a number");
        let (x, y, width, height, scale) = (
            parse_argument(3),
            parse_argument(4),
            parse_argument(5),
            parse_argument(6),
            parse_argument(7),
        );
        let out_width = (width * 2 + 1) * scale;
        let mut rgba = vec![255; (out_width * height * scale * 4) as usize];

        for (side, image) in [&first, &second].into_iter().enumerate() {
            for row in 0..height * scale {
                for column in 0..width * scale {
                    let color = pixel(image, x + column / scale, y + row / scale)
                        .unwrap_or_else(|| vec![255, 0, 255, 255]);
                    let target_x = column + u32::from(side == 1) * (width + 1) * scale;
                    let index = ((row * out_width + target_x) * 4) as usize;

                    rgba[index..index + 3].copy_from_slice(&color[..3]);
                    rgba[index + 3] = 255;
                }
            }
        }

        let image = RgbaImage {
            width: out_width,
            height: height * scale,
            rgba,
        };

        std::fs::write(&arguments[8], image.encode_png()).expect("the crop");

        return;
    }

    for point in &arguments[2..] {
        let (x, y) = point.split_once(',').expect("x,y");
        let (x, y) = (x.parse().expect("x"), y.parse().expect("y"));

        println!(
            "{point}: {:?} {:?}",
            pixel(&first, x, y),
            pixel(&second, x, y)
        );
    }
}
