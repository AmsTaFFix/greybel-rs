use std::sync::Arc;

use greybel_terminal_extension::{Command, MeshTriangle, MeshVertex, SceneFrame, SceneKind};

use super::ReferenceScene;

impl ReferenceScene {
    pub fn show_space(commands: &[Command]) -> Arc<SceneFrame> {
        Self::show_world(SceneKind::Space, commands)
    }

    pub fn create_all_spaces() -> Vec<Self> {
        vec![
            Self {
                name: "space-cube",
                commands: Self::create_planes()
                    .into_iter()
                    .take(1)
                    .chain([Self::create_cube(
                        1,
                        [96.0, 0.0, 32.0],
                        [30.0, 20.0, 10.0],
                        32.0,
                        255,
                    )])
                    .collect(),
            },
            Self {
                name: "space-mesh-behind-wall",
                commands: vec![
                    Self::create_wall(1, [64.0, -16.0, 64.0, 16.0], [0.0, 40.0], 255),
                    Self::create_cube(2, [112.0, 12.0, 24.0], [45.0, 0.0, 0.0], 40.0, 200),
                ],
            },
            Self {
                name: "space-pitch-up",
                commands: Self::create_walls()
                    .into_iter()
                    .chain(Self::create_planes())
                    .chain([
                        Command::Background {
                            object: 20,
                            image: 4,
                            turn_width: 64,
                            top: 0.0,
                        },
                        Self::create_cube(21, [96.0, -20.0, 48.0], [20.0, 0.0, 0.0], 24.0, 255),
                        Self::create_pitch_camera(0.0, 0.0, 32.0, 0.0, 20.0),
                    ])
                    .collect(),
            },
            Self {
                name: "space-pitch-down",
                commands: Self::create_walls()
                    .into_iter()
                    .chain(Self::create_planes())
                    .chain([
                        Self::create_cube(21, [72.0, 10.0, 12.0], [-30.0, 0.0, 45.0], 24.0, 255),
                        Command::Fade {
                            distance: 192.0,
                            level: 48,
                        },
                        Self::create_pitch_camera(0.0, 0.0, 40.0, 0.0, -25.0),
                    ])
                    .collect(),
            },
        ]
    }

    pub fn create_cube(
        object: u32,
        position: [f64; 3],
        angles: [f64; 3],
        size: f64,
        light: u8,
    ) -> Command {
        let half = size / 2.0;
        let texel = 8.0;
        let faces: [[[f64; 3]; 4]; 6] = [
            [
                [1.0, -1.0, 1.0],
                [1.0, 1.0, 1.0],
                [1.0, 1.0, -1.0],
                [1.0, -1.0, -1.0],
            ],
            [
                [-1.0, 1.0, 1.0],
                [-1.0, -1.0, 1.0],
                [-1.0, -1.0, -1.0],
                [-1.0, 1.0, -1.0],
            ],
            [
                [-1.0, -1.0, 1.0],
                [1.0, -1.0, 1.0],
                [1.0, -1.0, -1.0],
                [-1.0, -1.0, -1.0],
            ],
            [
                [1.0, 1.0, 1.0],
                [-1.0, 1.0, 1.0],
                [-1.0, 1.0, -1.0],
                [1.0, 1.0, -1.0],
            ],
            [
                [-1.0, -1.0, 1.0],
                [-1.0, 1.0, 1.0],
                [1.0, 1.0, 1.0],
                [1.0, -1.0, 1.0],
            ],
            [
                [-1.0, 1.0, -1.0],
                [-1.0, -1.0, -1.0],
                [1.0, -1.0, -1.0],
                [1.0, 1.0, -1.0],
            ],
        ];
        let corners = [[0.0, 0.0], [texel, 0.0], [texel, texel], [0.0, texel]];
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();

        for (index, face) in faces.iter().enumerate() {
            let start = u32::try_from(index * 4).expect("a small index");

            for (sign, [u, v]) in face.iter().zip(corners) {
                vertices.push(MeshVertex {
                    x: sign[0] * half,
                    y: sign[1] * half,
                    z: sign[2] * half,
                    u,
                    v,
                });
            }

            triangles.push(MeshTriangle {
                a: start,
                b: start + 1,
                c: start + 2,
            });
            triangles.push(MeshTriangle {
                a: start,
                b: start + 2,
                c: start + 3,
            });
        }

        let [yaw, pitch, roll] = angles;

        Command::Mesh {
            object,
            image: 5,
            vertices,
            triangles,
            x: position[0],
            y: position[1],
            z: position[2],
            yaw,
            pitch,
            roll,
            scale: 1.0,
            light,
        }
    }
}
