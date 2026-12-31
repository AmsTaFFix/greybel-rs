use std::io::Cursor;
use std::path::{Path, PathBuf};

use greyhack_terminal_text::{LineSplitRule, RgbaImage, TerminalImage, TerminalReport};
use greyhack_test_support_client::fixtures::{TERMINAL_LAYOUTS, TerminalLayout};
use greyhack_test_support_client::{TestClient, TestClientOptions};

use crate::support::game::run_game_capture_test;

const WIDTH: u16 = 1000;
const HEIGHT: u16 = 600;
const INK_THRESHOLD: f32 = 24.0;
const COLOR_TOLERANCE: u8 = 24;
const PITCH_TOLERANCE_FLOOR: f64 = 1.5;
const PITCH_TOLERANCE_SHARE: f64 = 0.03;
const STRONGEST_INK_DIVISOR: usize = 10;
// The mirror's frame and scrollbar have no counterpart in the simulator image.
const CONTENT_EDGE_MARGIN: u32 = 2;
const CONTENT_RIGHT_MARGIN: u32 = 10;

#[derive(Debug)]
pub(super) struct InkRow {
    pub(super) top: u32,
    pub(super) height: u32,
    pub(super) left: u32,
    pub(super) right: u32,
    pub(super) color: [u8; 3],
}

#[test]
fn should_measure_game_and_simulator_terminal_parity() {
    run_game_capture_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let client = TestClient::connect(TestClientOptions::with_port(port))
            .await
            .expect("the test-support client connects");
        let mut mismatches = Vec::new();

        for layout in TERMINAL_LAYOUTS {
            compare_layout(&client, layout, &mut mismatches).await;
        }

        assert!(mismatches.is_empty(), "{}", mismatches.join("\n\n"));
    });
}

async fn compare_layout(
    client: &TestClient,
    layout: &TerminalLayout,
    mismatches: &mut Vec<String>,
) {
    let result = client
        .capture_mirror(layout.source, WIDTH.into(), HEIGHT.into(), 1)
        .await
        .unwrap_or_else(|error| panic!("{} game capture: {error}", layout.name));

    assert!(
        !result.is_failed,
        "{} game script: {}",
        layout.name, result.output
    );

    let game_png = result.png.expect("the mirror returns a PNG").0;
    let report = TerminalReport::new(
        &[result.output],
        LineSplitRule::Game,
        f32::from(WIDTH),
        f32::from(HEIGHT),
    );
    let simulator_png = TerminalImage::draw(report.view(), 1.0).encode_png();
    let game = decode_png(&game_png);
    let simulator = decode_png(&simulator_png);
    let game_rows = measure_rows(&game);
    let simulator_rows = measure_rows(&simulator);
    let differences = compare_rows(&game_rows, &simulator_rows);
    let parity_failures: Vec<&Difference> = differences
        .iter()
        .filter(|difference| !layout.parity_exclusions.contains(&difference.key.as_str()))
        .collect();
    let stale_keys: Vec<&str> = layout
        .parity_exclusions
        .iter()
        .copied()
        .filter(|key| !differences.iter().any(|difference| difference.key == *key))
        .collect();

    if !differences.is_empty() {
        let folder = create_output_folder(layout.name);

        write_png(&folder.join("game.png"), &game_png);
        write_png(&folder.join("simulator.png"), &simulator_png);
        write_png(
            &folder.join("overlay.png"),
            &create_overlay(&game, &simulator),
        );
        std::fs::write(
            folder.join("measurements.txt"),
            format!(
                "Differences:\n{}\n\nGame rows:\n{game_rows:#?}\n\nSimulator rows:\n{simulator_rows:#?}\n",
                Difference::format_list(&differences)
            ),
        )
        .expect("measurements write");
    }

    if !parity_failures.is_empty() {
        mismatches.push(format!(
            "{}: parity failures (images in target/game-parity/{}):\n{}",
            layout.name,
            layout.name,
            parity_failures
                .iter()
                .map(|difference| difference.to_string())
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }

    if !stale_keys.is_empty() {
        mismatches.push(format!(
            "{}: parity exclusions that now match; remove them from the layout: {}",
            layout.name,
            stale_keys.join(", ")
        ));
    }
}

struct Difference {
    key: String,
    detail: String,
}

impl Difference {
    fn format_list(differences: &[Self]) -> String {
        differences
            .iter()
            .map(Self::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl std::fmt::Display for Difference {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.key, self.detail)
    }
}

pub(super) fn measure_rows(image: &RgbaImage) -> Vec<InkRow> {
    let background = pixel(image, image.width / 2, image.height / 2);
    let mut rows: Vec<InkRow> = Vec::new();

    for y in CONTENT_EDGE_MARGIN..image.height - CONTENT_EDGE_MARGIN {
        let ink: Vec<u32> = (CONTENT_EDGE_MARGIN..image.width - CONTENT_RIGHT_MARGIN)
            .filter(|&x| is_ink(pixel(image, x, y), background))
            .collect();

        if ink.is_empty() {
            continue;
        }

        let left = ink[0];
        let right = ink[ink.len() - 1];

        if let Some(row) = rows.last_mut()
            && y == row.top + row.height
        {
            row.height += 1;
            row.left = row.left.min(left);
            row.right = row.right.max(right);
        } else {
            rows.push(InkRow {
                top: y,
                height: 1,
                left,
                right,
                color: [0; 3],
            });
        }
    }

    for row in &mut rows {
        row.color = measure_color(image, background, row);
    }

    rows
}

fn measure_color(image: &RgbaImage, background: [u8; 4], row: &InkRow) -> [u8; 3] {
    let mut ink: Vec<(f32, [u8; 4])> = (row.top..row.top + row.height)
        .flat_map(|y| (row.left..=row.right).map(move |x| (x, y)))
        .map(|(x, y)| pixel(image, x, y))
        .map(|pixel| (color_distance(pixel, background), pixel))
        .filter(|(strength, _)| *strength >= INK_THRESHOLD)
        .collect();

    ink.sort_by(|left, right| right.0.total_cmp(&left.0));

    let strongest_ink = &ink[..ink.len().div_ceil(STRONGEST_INK_DIVISOR)];

    std::array::from_fn(|channel| {
        let sum: usize = strongest_ink
            .iter()
            .map(|(_, pixel)| usize::from(pixel[channel]))
            .sum();

        u8::try_from(sum / strongest_ink.len())
            .expect("a mean of channel values is a channel value")
    })
}

fn compare_rows(game_rows: &[InkRow], simulator_rows: &[InkRow]) -> Vec<Difference> {
    let mut differences = Vec::new();

    if game_rows.len() != simulator_rows.len() {
        differences.push(Difference {
            key: "row count".to_owned(),
            detail: format!(
                "game {}, simulator {}",
                game_rows.len(),
                simulator_rows.len()
            ),
        });
    }

    for (index, (game, simulator)) in game_rows.iter().zip(simulator_rows).enumerate() {
        let row = index + 1;
        let pitch = if index == 0 {
            game.height.max(1)
        } else {
            game.top - game_rows[index - 1].top
        };
        let tolerance = PITCH_TOLERANCE_FLOOR.max(f64::from(pitch) * PITCH_TOLERANCE_SHARE);
        let mut compare = |label: &str, game: u32, simulator: u32| {
            let difference = game.abs_diff(simulator);

            if f64::from(difference) > tolerance {
                differences.push(Difference {
                    key: format!("row {row} {label}"),
                    detail: format!(
                        "game {game}, simulator {simulator}, difference {difference}, tolerance {tolerance:.2}"
                    ),
                });
            }
        };

        compare("top", game.top, simulator.top);
        compare("height", game.height, simulator.height);
        compare("left edge", game.left, simulator.left);
        compare("right edge", game.right, simulator.right);

        let channel_difference = game
            .color
            .iter()
            .zip(simulator.color)
            .map(|(game, simulator)| game.abs_diff(simulator))
            .max()
            .unwrap_or(0);

        if channel_difference > COLOR_TOLERANCE {
            differences.push(Difference {
                key: format!("row {row} color"),
                detail: format!("game {:?}, simulator {:?}", game.color, simulator.color),
            });
        }
    }

    differences
}

fn create_overlay(game: &RgbaImage, simulator: &RgbaImage) -> Vec<u8> {
    assert_eq!(
        (game.width, game.height),
        (simulator.width, simulator.height)
    );

    let game_background = pixel(game, game.width / 2, game.height / 2);
    let simulator_background = pixel(simulator, simulator.width / 2, simulator.height / 2);
    let mut rgba = Vec::with_capacity(game.rgba.len());

    for (x, y) in (0..game.height).flat_map(|y| (0..game.width).map(move |x| (x, y))) {
        let game_pixel = pixel(game, x, y);
        let simulator_pixel = pixel(simulator, x, y);
        let is_content = x >= CONTENT_EDGE_MARGIN
            && y >= CONTENT_EDGE_MARGIN
            && x < game.width - CONTENT_RIGHT_MARGIN
            && y < game.height - CONTENT_EDGE_MARGIN;
        let is_game_ink = is_content && is_ink(game_pixel, game_background);
        let is_simulator_ink = is_content && is_ink(simulator_pixel, simulator_background);
        let color = match (is_game_ink, is_simulator_ink) {
            (true, true) => [255, 255, 255, 255],
            (true, false) => [255, 64, 64, 255],
            (false, true) => [64, 192, 255, 255],
            (false, false) => game_background,
        };

        rgba.extend(color);
    }

    rgba
}

pub(super) fn decode_png(bytes: &[u8]) -> RgbaImage {
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .expect("a PNG header");
    let mut buffer = vec![0; reader.output_buffer_size().expect("a PNG size")];
    let info = reader.next_frame(&mut buffer).expect("PNG pixels");

    assert_eq!(info.bit_depth, png::BitDepth::Eight);

    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buffer[..info.buffer_size()]
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255])
            .collect(),
        color => panic!("unsupported PNG color type {color:?}"),
    };

    RgbaImage {
        width: info.width,
        height: info.height,
        rgba,
    }
}

pub(super) fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let offset = ((y * image.width + x) * 4) as usize;

    image.rgba[offset..offset + 4].try_into().unwrap()
}

fn is_ink(pixel: [u8; 4], background: [u8; 4]) -> bool {
    color_distance(pixel, background) >= INK_THRESHOLD
}

fn color_distance(first: [u8; 4], second: [u8; 4]) -> f32 {
    first
        .iter()
        .zip(second)
        .map(|(first, second)| {
            let difference = f32::from(*first) - f32::from(second);

            difference * difference
        })
        .sum::<f32>()
        .sqrt()
}

fn create_output_folder(layout: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("target/game-parity")
        .join(layout);

    std::fs::create_dir_all(&folder).expect("the parity output folder");

    folder
}

fn write_png(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).expect("a parity PNG writes");
}
