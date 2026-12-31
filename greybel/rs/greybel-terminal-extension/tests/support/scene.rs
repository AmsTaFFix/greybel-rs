use greybel_terminal_extension::{
    Area, Command, LevelSettings, ObjectContent, Placement, Point, RegionLayout, Rgba, SceneCamera,
    SceneKind, SceneModel, SceneObject, SceneRectangle,
};
use serde_json::{Map, Value, json};

use crate::support::create_commands;

pub struct SceneFixture {
    pub name: String,
    pub commands: Vec<Command>,
    pub errors: Vec<(usize, String)>,
    pub expectation: Map<String, Value>,
    pub naive_reference: bool,
}

impl SceneFixture {
    const KEYS: [&str; 7] = [
        "images",
        "memory",
        "triangles",
        "scene",
        "objects",
        "frame",
        "frame_images",
    ];

    pub fn read_all() -> Vec<Self> {
        let fixtures: Vec<Value> =
            serde_json::from_str(include_str!("../fixtures/scene.json")).expect("valid fixtures");

        fixtures
            .into_iter()
            .map(|fixture| Self {
                name: fixture["name"].as_str().expect("a name").to_owned(),
                commands: create_commands(&fixture["commands"]),
                errors: fixture
                    .get("errors")
                    .and_then(Value::as_array)
                    .map(|errors| {
                        errors
                            .iter()
                            .map(|error| {
                                (
                                    usize::try_from(error["index"].as_u64().expect("an index"))
                                        .expect("a small index"),
                                    error["message"].as_str().expect("a message").to_owned(),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                expectation: Self::KEYS
                    .iter()
                    .filter_map(|&key| {
                        fixture
                            .get(key)
                            .map(|value| (key.to_owned(), value.clone()))
                    })
                    .collect(),
                naive_reference: fixture["naive_reference"].as_bool().unwrap_or(false),
            })
            .collect()
    }

    pub fn describe(&self, model: &SceneModel) -> Map<String, Value> {
        let mut model = model.clone();

        self.expectation
            .iter()
            .map(|(key, expectation)| {
                let value = match key.as_str() {
                    "images" => Value::Object(
                        expectation
                            .as_object()
                            .expect("images by id")
                            .keys()
                            .map(|id| {
                                (
                                    id.clone(),
                                    Self::describe_image(
                                        &mut model,
                                        id.parse().expect("an image id"),
                                    ),
                                )
                            })
                            .collect(),
                    ),
                    "memory" => json!(model.memory()),
                    "triangles" => json!(model.triangle_count()),
                    "scene" => Self::describe_scene(&model),
                    "objects" => Value::Array(
                        model
                            .objects()
                            .map(|(id, object)| Self::describe_object(id, object))
                            .collect(),
                    ),
                    "frame_images" => Self::describe_frame_images(&model),
                    _ => Self::describe_frame(&model),
                };

                (key.clone(), value)
            })
            .collect()
    }

    pub fn describe_color(color: Rgba) -> Value {
        json!(format!(
            "{:02x}{:02x}{:02x}{:02x}",
            color.r, color.g, color.b, color.a
        ))
    }

    fn describe_image(model: &mut SceneModel, id: u32) -> Value {
        let Some((width, height, pivot)) = model
            .image(id)
            .map(|image| (image.width(), image.height(), image.pivot()))
        else {
            return Value::Null;
        };
        let colors = model.resolve_image(id).expect("an image");
        let mut value = json!({
            "width": width,
            "height": height,
            "pixels": colors.iter().map(|&color| Self::describe_color(color)).collect::<Vec<_>>(),
        });

        if let Some(pivot) = pivot {
            value["pivot"] = Self::describe_point(pivot);
        }

        value
    }

    fn describe_scene(model: &SceneModel) -> Value {
        model.scene().map_or(Value::Null, |scene| {
            let mut value = json!({
                "kind": format!("{:?}", scene.kind),
                "area": Self::describe_rectangle(scene.area),
                "scale": scene.scale,
                "background": Self::describe_color(scene.background),
                "camera": Self::describe_camera(scene.camera),
            });

            if scene.kind != SceneKind::Flat
                && let Some(level) = model.level()
            {
                value["level"] = Self::describe_level(level);
            }

            value
        })
    }

    fn describe_level(level: LevelSettings) -> Value {
        let camera = level.camera;

        json!({
            "camera": [camera.x, camera.y, camera.z, camera.angle, camera.pitch, camera.field_of_view, camera.shift],
            "fade": [level.fade_distance, level.fade_level],
            "flash": Self::describe_color(level.flash),
        })
    }

    fn describe_frame(model: &SceneModel) -> Value {
        model.region_layout().scene.map_or(Value::Null, |frame| {
            let mut value = json!({
                "version": frame.version,
                "area": Self::describe_rectangle(frame.area),
                "scale": f64::from(frame.scale),
                "background": Self::describe_color(frame.background),
                "camera": Self::describe_camera(frame.camera),
                "objects": frame.objects.iter().map(|entry| entry.id).collect::<Vec<_>>(),
                "images": frame.images.keys().collect::<Vec<_>>(),
            });

            if frame.kind != SceneKind::Flat {
                value["level"] = Self::describe_level(frame.level);
            } else if frame.level.flash.a > 0 {
                value["flash"] = Self::describe_color(frame.level.flash);
            }

            value
        })
    }

    fn describe_frame_images(model: &SceneModel) -> Value {
        model.region_layout().scene.map_or(Value::Null, |frame| {
            Value::Object(
                frame
                    .images
                    .iter()
                    .map(|(id, image)| {
                        (
                            id.to_string(),
                            image
                                .colors
                                .iter()
                                .map(|&color| Self::describe_color(color))
                                .collect(),
                        )
                    })
                    .collect(),
            )
        })
    }

    fn describe_object(id: u32, object: &SceneObject) -> Value {
        let mut value = json!({
            "id": id,
            "kind": object.content.kind(),
            "placement": [
                object.placement.x,
                object.placement.y,
                object.placement.rotation,
                object.placement.scale_x,
                object.placement.scale_y,
            ],
            "order": object.order,
            "tint": Self::describe_color(object.tint),
            "isVisible": object.is_visible,
        });

        if object.is_screen {
            value["isScreen"] = json!(true);
        }

        if object.scroll != SceneObject::DEFAULT_SCROLL {
            value["scroll"] = Self::describe_point(object.scroll);
        }

        let content = match &object.content {
            ObjectContent::Sprite {
                image,
                source,
                pivot,
                has_pivot,
            } => json!({
                "image": image,
                "source": Self::describe_area(*source),
                "pivot": Self::describe_point(*pivot),
                "hasPivot": has_pivot,
            }),
            ObjectContent::Shape {
                points,
                fill,
                outline,
                outline_width,
            } => json!({
                "points": points.iter().map(|&point| Self::describe_point(point)).collect::<Vec<_>>(),
                "fill": Self::describe_color(*fill),
                "outline": Self::describe_color(*outline),
                "outlineWidth": outline_width,
            }),
            ObjectContent::Segment {
                start,
                end,
                color,
                width,
            } => json!({
                "start": Self::describe_point(*start),
                "end": Self::describe_point(*end),
                "color": Self::describe_color(*color),
                "width": width,
            }),
            ObjectContent::Text {
                text,
                size,
                color,
                is_sharp,
            } => {
                let mut value = json!({
                    "text": text,
                    "size": size,
                    "color": Self::describe_color(*color),
                });

                if *is_sharp {
                    value["isSharp"] = json!(true);
                }

                value
            }
            ObjectContent::Tilemap {
                image,
                tile_width,
                tile_height,
                columns,
                rows,
                tiles,
            } => json!({
                "image": image,
                "tileWidth": tile_width,
                "tileHeight": tile_height,
                "columns": columns,
                "rows": rows,
                "tiles": tiles,
            }),
            content => Self::describe_level_object(object, content),
        };

        value
            .as_object_mut()
            .expect("an object")
            .extend(content.as_object().expect("content fields").clone());

        value
    }

    fn describe_level_object(object: &SceneObject, content: &ObjectContent) -> Value {
        match content {
            ObjectContent::Wall {
                image,
                start,
                end,
                bottom,
                top,
                u,
                v,
            } => json!({
                "image": image,
                "start": Self::describe_point(*start),
                "end": Self::describe_point(*end),
                "bottom": bottom,
                "top": top,
                "texel": [u, v],
                "light": object.light,
            }),
            ObjectContent::Plane {
                image,
                points,
                z,
                u,
                v,
            } => json!({
                "image": image,
                "points": points.iter().map(|&point| Self::describe_point(point)).collect::<Vec<_>>(),
                "z": z,
                "texel": [u, v],
                "light": object.light,
            }),
            ObjectContent::Billboard {
                image,
                source,
                pivot,
                has_pivot,
                z,
            } => json!({
                "image": image,
                "source": Self::describe_area(*source),
                "pivot": Self::describe_point(*pivot),
                "hasPivot": has_pivot,
                "z": z,
                "light": object.light,
            }),
            ObjectContent::Mesh {
                image,
                vertices,
                triangles,
                z,
                pitch,
                roll,
            } => json!({
                "image": image,
                "vertices": vertices.iter().map(|vertex| [vertex.x, vertex.y, vertex.z, vertex.u, vertex.v]).collect::<Vec<_>>(),
                "triangles": triangles.iter().map(|triangle| [triangle.a, triangle.b, triangle.c]).collect::<Vec<_>>(),
                "z": z,
                "pitch": pitch,
                "roll": roll,
                "light": object.light,
            }),
            ObjectContent::Background {
                image,
                turn_width,
                top,
            } => json!({
                "image": image,
                "turnWidth": turn_width,
                "top": top,
            }),
            _ => Value::Null,
        }
    }

    fn describe_area(area: Area) -> Value {
        json!([area.x, area.y, area.width, area.height])
    }

    fn describe_rectangle(area: SceneRectangle) -> Value {
        json!([area.x, area.y, area.width, area.height])
    }

    fn describe_point(point: Point) -> Value {
        json!([point.x, point.y])
    }

    fn describe_camera(camera: SceneCamera) -> Value {
        json!([camera.x, camera.y, camera.zoom])
    }
}

pub struct SceneCommand;

impl SceneCommand {
    pub const IDENTITY: Placement = Placement {
        x: 0.0,
        y: 0.0,
        rotation: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
    };

    pub fn create_model() -> SceneModel {
        let mut model = SceneModel::default();

        model
            .apply(&Command::Scene {
                kind: SceneKind::Flat,
                area: SceneRectangle {
                    x: 0.0,
                    y: 0.0,
                    width: 8,
                    height: 8,
                },
                scale: 1.0,
                background: 0,
            })
            .expect("a scene");

        model
    }

    pub const fn create_segment(object: u32, order: i32) -> Command {
        Command::Segment {
            object,
            x0: 0.0,
            y0: 0.0,
            x1: 1.0,
            y1: 0.0,
            color: 0xffff_ffff,
            width: 1.0,
            placement: Self::IDENTITY,
            order,
        }
    }

    pub fn create_text(object: u32) -> Command {
        Command::Text {
            object,
            text: "a".to_owned(),
            size: 8,
            color: 0xffff_ffff,
            is_sharp: false,
            placement: Self::IDENTITY,
            order: 0,
        }
    }
}

pub fn create_region_layout(dock: &str, x: f64, y: f64) -> RegionLayout {
    let mut model = SceneModel::default();

    for command in create_commands(&json!([
        {"Scene": {"kind": "Flat", "area": {"x": x, "y": y, "width": 100, "height": 50}, "scale": 2.0, "background": 255}},
        {"Show": {}},
        {"Dock": {"side": dock}},
    ])) {
        model.apply(&command).expect("a scene command");
    }

    model.region_layout()
}
