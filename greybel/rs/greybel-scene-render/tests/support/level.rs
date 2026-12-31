use std::sync::Arc;

use greybel_terminal_extension::{Command, SceneFrame, SceneKind, SceneModel};

use super::ReferenceScene;

impl ReferenceScene {
    pub const LEVEL_HEIGHT: u32 = 40;
    pub const LEVEL_WIDTH: u32 = 64;

    pub fn show_level(commands: &[Command]) -> Arc<SceneFrame> {
        Self::show_world(SceneKind::Level, commands)
    }

    pub fn show_world(kind: SceneKind, commands: &[Command]) -> Arc<SceneFrame> {
        Self::show_sized_world(kind, Self::LEVEL_HEIGHT, commands)
    }

    pub fn show_sized_world(kind: SceneKind, height: u32, commands: &[Command]) -> Arc<SceneFrame> {
        let mut model = SceneModel::default();
        let setup = Self::create_level_images().into_iter().chain([
            Command::Scene {
                kind,
                area: Self::create_scene_rectangle(Self::LEVEL_WIDTH, height),
                scale: 1.0,
                background: 0x1020_30ff,
            },
            Self::create_level_camera(0.0, 0.0, 32.0, 0.0),
        ]);

        for command in setup.chain(commands.iter().cloned()).chain([Command::Show]) {
            model.apply(&command).expect("a valid level command");
        }

        model.region_layout().scene.expect("a shown frame")
    }

    pub fn create_all_levels() -> Vec<Self> {
        vec![
            Self {
                name: "level-walls",
                commands: Self::create_walls(),
            },
            Self {
                name: "level-planes",
                commands: Self::create_walls()
                    .into_iter()
                    .chain(Self::create_planes())
                    .collect(),
            },
            Self {
                name: "level-billboards",
                commands: Self::create_billboards(),
            },
            Self {
                name: "level-background",
                commands: vec![
                    Command::Background {
                        object: 1,
                        image: 4,
                        turn_width: 64,
                        top: 0.0,
                    },
                    Self::create_level_camera(0.0, 0.0, 32.0, 22.5),
                    Self::create_wall(2, [128.0, -16.0, 128.0, 16.0], [0.0, 24.0], 255),
                ],
            },
            Self {
                name: "level-shift",
                commands: Self::create_shift_view(),
            },
            Self {
                name: "level-fade",
                commands: Self::create_walls()
                    .into_iter()
                    .chain(Self::create_planes())
                    .chain([Command::Fade {
                        distance: 160.0,
                        level: 32,
                    }])
                    .collect(),
            },
            Self {
                name: "level-flash",
                commands: Self::create_walls()
                    .into_iter()
                    .chain([Command::Flash { color: 0xff00_0080 }])
                    .collect(),
            },
            Self {
                name: "level-screen",
                commands: Self::create_walls()
                    .into_iter()
                    .chain(Self::create_billboards())
                    .chain([Command::Flash { color: 0xff00_0080 }])
                    .chain(Self::create_screen())
                    .collect(),
            },
        ]
    }

    pub fn create_screen() -> Vec<Command> {
        let identity = Self::create_placement(0.0, 0.0, 0.0, 1.0, 1.0);

        vec![
            Command::Rectangle {
                object: 20,
                area: Self::create_shape_area(0.0, 30.0, 64.0, 10.0),
                fill: 0x4040_40ff,
                outline: Self::WHITE,
                outline_width: 1.0,
                placement: identity,
                order: 0,
            },
            Command::Sprite {
                object: 21,
                image: 3,
                source: Self::create_area(0, 0, 4, 8),
                has_pivot: true,
                pivot: Self::create_point(2.0, 8.0),
                placement: Self::create_placement(40.0, 39.0, 0.0, 1.0, 1.0),
                order: 1,
            },
            Command::Text {
                object: 22,
                text: "HP".to_owned(),
                size: 8,
                color: 0xffff_00ff,
                is_sharp: false,
                placement: Self::create_placement(3.0, 31.0, 0.0, 1.0, 1.0),
                order: 1,
            },
            Command::Segment {
                object: 23,
                x0: 30.0,
                y0: 4.0,
                x1: 34.0,
                y1: 4.0,
                color: Self::GREEN,
                width: 1.0,
                placement: identity,
                order: 1,
            },
            Command::Rectangle {
                object: 24,
                area: Self::create_shape_area(46.0, 2.0, 16.0, 8.0),
                fill: 0x0000_ff80,
                outline: 0,
                outline_width: 0.0,
                placement: identity,
                order: 2,
            },
        ]
    }

    pub const fn create_level_camera(x: f64, y: f64, z: f64, angle: f64) -> Command {
        Self::create_pitch_camera(x, y, z, angle, 0.0)
    }

    pub const fn create_pitch_camera(x: f64, y: f64, z: f64, angle: f64, pitch: f64) -> Command {
        Self::create_shift_camera([x, y, z, angle, pitch], 0.0)
    }

    pub const fn create_shift_camera(place: [f64; 5], shift: f64) -> Command {
        let [x, y, z, angle, pitch] = place;

        Command::LevelCamera {
            x,
            y,
            z,
            angle,
            pitch,
            field_of_view: 90.0,
            shift,
        }
    }

    pub const fn create_wall(
        object: u32,
        points: [f64; 4],
        heights: [f64; 2],
        light: u8,
    ) -> Command {
        let [x0, y0, x1, y1] = points;

        Command::Wall {
            object,
            image: 1,
            x0,
            y0,
            x1,
            y1,
            bottom: heights[0],
            top: heights[1],
            u: 0.0,
            v: 0.0,
            light,
        }
    }

    pub const fn create_billboard(object: u32, x: f64, y: f64, z: f64, light: u8) -> Command {
        Command::Billboard {
            object,
            image: 3,
            source: Self::create_area(0, 0, 4, 8),
            has_pivot: true,
            pivot: Self::create_point(2.0, 8.0),
            x,
            y,
            z,
            scale_x: 4.0,
            scale_y: 4.0,
            light,
        }
    }

    pub fn create_level_images() -> Vec<Command> {
        let checker = |first: u16, second: u16| -> Vec<u16> {
            (0..1024)
                .map(|index| {
                    if (index % 32 / 8 + index / 32 / 8) % 2 == 0 {
                        first
                    } else {
                        second
                    }
                })
                .collect()
        };
        let figure = vec![
            4, 2, 2, 4, 2, 2, 2, 2, 2, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 4, 4, 2, 2,
            4, 4, 2,
        ];
        let sky = (0..128)
            .map(|index| match index % 16 {
                0 => 7,
                column if column < 8 => 6,
                _ => 5,
            })
            .collect();

        vec![
            Command::Palette {
                first: 0,
                colors: vec![
                    Self::RED,
                    Self::WHITE,
                    Self::BLUE,
                    0xffff_00ff,
                    0,
                    0x4060_c0ff,
                    0x80a0_e0ff,
                    0xffd0_00ff,
                    Self::GREEN,
                    0x0060_00ff,
                ],
            },
            Command::Image {
                image: 1,
                width: 32,
                height: 32,
                has_pivot: false,
                pivot: Self::create_point(0.0, 0.0),
                pixels: checker(0, 1),
            },
            Command::Image {
                image: 2,
                width: 32,
                height: 32,
                has_pivot: false,
                pivot: Self::create_point(0.0, 0.0),
                pixels: checker(8, 9),
            },
            Command::Image {
                image: 3,
                width: 4,
                height: 8,
                has_pivot: false,
                pivot: Self::create_point(0.0, 0.0),
                pixels: figure,
            },
            Command::Image {
                image: 4,
                width: 16,
                height: 8,
                has_pivot: false,
                pivot: Self::create_point(0.0, 0.0),
                pixels: sky,
            },
            Command::Image {
                image: 5,
                width: 8,
                height: 8,
                has_pivot: false,
                pivot: Self::create_point(0.0, 0.0),
                pixels: (0..64)
                    .map(|index| [0, 1, 2, 3][index % 8 / 4 + index / 32 * 2])
                    .collect(),
            },
        ]
    }

    pub fn create_shift_view() -> Vec<Command> {
        Self::create_walls()
            .into_iter()
            .chain(Self::create_planes())
            .chain([
                Self::create_billboard(40, 112.0, 0.0, 0.0, 255),
                Self::create_billboard(41, 88.0, 10.0, 0.0, 96),
                Command::Background {
                    object: 30,
                    image: 4,
                    turn_width: 64,
                    top: -12.0,
                },
                Self::create_shift_camera([0.0, 0.0, 32.0, 0.0, 8.0], 10.0),
            ])
            .collect()
    }

    pub fn create_walls() -> Vec<Command> {
        vec![
            Self::create_wall(1, [160.0, -64.0, 160.0, 64.0], [0.0, 64.0], 200),
            Self::create_wall(2, [16.0, -64.0, 160.0, -64.0], [0.0, 64.0], 255),
            Self::create_wall(3, [160.0, 64.0, 16.0, 64.0], [0.0, 64.0], 255),
        ]
    }

    pub fn create_planes() -> Vec<Command> {
        let corners = [(16.0, -64.0), (160.0, -64.0), (160.0, 64.0), (16.0, 64.0)]
            .map(|(x, y)| Self::create_point(x, y))
            .to_vec();

        [(10, 0.0, 255), (11, 64.0, 128)]
            .into_iter()
            .map(|(object, z, light)| Command::Plane {
                object,
                image: 2,
                points: corners.clone(),
                z,
                u: 0.0,
                v: 0.0,
                light,
            })
            .collect()
    }

    pub fn create_billboards() -> Vec<Command> {
        vec![
            Self::create_wall(1, [64.0, -24.0, 64.0, 24.0], [0.0, 12.0], 255),
            Self::create_billboard(2, 112.0, 0.0, 0.0, 255),
            Self::create_billboard(3, 88.0, 10.0, 0.0, 255),
            Self::create_billboard(4, 72.0, -28.0, 0.0, 96),
        ]
    }
}
