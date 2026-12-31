use std::sync::Arc;

use greybel_terminal_extension::{
    Area, Command, CommandError, DockSide, ObjectContent, Point, RegionLayout, Rgba, SceneKind,
    SceneModel, SceneRectangle, ShapeArea, TerminalSize,
};
use serde_json::json;

use crate::support::reference::{step_reference_column, trace_reference_line};
use crate::support::{
    SceneCommand, SceneFixture, create_command, create_commands, create_region_layout,
};

#[test]
fn should_apply_the_shared_scene_fixtures() {
    for fixture in SceneFixture::read_all() {
        let mut model = SceneModel::default();
        let mut errors = Vec::new();

        for (index, command) in fixture.commands.iter().enumerate() {
            if let Err(error) = model.apply(command) {
                errors.push((index, error.to_string()));
            }
        }

        assert_eq!(errors, fixture.errors, "{}", fixture.name);
        assert_eq!(
            fixture.describe(&model),
            fixture.expectation,
            "{}",
            fixture.name
        );
    }
}

#[test]
fn should_match_naive_line_and_column_reference_fixtures() {
    for fixture in SceneFixture::read_all()
        .into_iter()
        .filter(|fixture| fixture.naive_reference)
    {
        let mut model = SceneModel::default();
        let mut reference = SceneModel::default();
        let mut source_heights = std::collections::BTreeMap::new();

        for command in &fixture.commands {
            model.apply(command).expect("an image command");

            if let Command::Image { image, height, .. } = command {
                source_heights.insert(*image, *height);
            }

            if let Command::ColumnBatch {
                image,
                source,
                columns,
            } = command
            {
                for column in columns {
                    for (y, source_y) in step_reference_column(*column, source_heights[source]) {
                        reference
                            .apply(&Command::Blit {
                                image: *image,
                                source: *source,
                                area: Area {
                                    x: column.x,
                                    y,
                                    width: 1,
                                    height: 1,
                                },
                                source_area: Area {
                                    x: i32::try_from(column.source_x).expect("a small column"),
                                    y: source_y,
                                    width: 1,
                                    height: 1,
                                },
                                shade: column.shade,
                            })
                            .expect("a reference pixel");
                    }
                }
            } else if let Command::LineBatch { image, lines } = command {
                for line in lines {
                    for (x, y) in trace_reference_line(*line) {
                        reference
                            .apply(&Command::Fill {
                                image: *image,
                                area: Area {
                                    x,
                                    y,
                                    width: 1,
                                    height: 1,
                                },
                                color: line.color,
                            })
                            .expect("a reference pixel");
                    }
                }
            } else {
                reference.apply(command).expect("an image command");
            }
        }

        let ids: Vec<u32> = model.image_ids().collect();

        for id in ids {
            assert_eq!(
                model.resolve_image(id),
                reference.resolve_image(id),
                "{}",
                fixture.name
            );
        }
    }
}

#[test]
fn should_compute_the_shared_region_fixture() {
    let fixtures: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("fixtures/region.json")).expect("valid fixtures");

    for fixture in fixtures {
        let window = TerminalSize::new(
            u32::try_from(fixture["window"]["width"].as_u64().expect("width")).expect("width"),
            u32::try_from(fixture["window"]["height"].as_u64().expect("height")).expect("height"),
        );
        let mut model = SceneModel::default();

        for command in create_commands(&fixture["commands"]) {
            model.apply(&command).expect("a scene command");
        }

        let frame = model.region_layout();
        let region = frame.region(window);

        assert_eq!(
            create_commands(&json!([{"Dock": {"side": fixture["dock"]}}])),
            [Command::Dock { side: frame.dock }]
        );
        assert_eq!(
            [
                region.y,
                region.width,
                region.height,
                region.text_y,
                region.text_height
            ]
            .map(f64::from),
            [
                &fixture["region"]["y"],
                &fixture["region"]["width"],
                &fixture["region"]["height"],
                &fixture["text_area"]["y"],
                &fixture["text_area"]["height"],
            ]
            .map(|value| value.as_f64().expect("a number"))
        );
        assert_eq!(region.text_size(), model.text_size(window));
        assert_eq!(
            [region.text_size().width, region.text_size().height].map(u64::from),
            [
                &fixture["text_size"]["width"],
                &fixture["text_size"]["height"]
            ]
            .map(|value| value.as_u64().expect("a size"))
        );
    }
}

#[test]
fn should_dock_the_region_and_reserve_a_text_line() {
    let mut model = SceneModel::default();

    for command in create_commands(&json!([
        {"Scene": {"kind": "Flat", "area": {"x": 0, "y": 0, "width": 256, "height": 512}, "scale": 2.0, "background": 255}},
        {"Show": {}},
        {"Dock": {"side": "Bottom"}},
    ])) {
        model.apply(&command).expect("a scene command");
    }

    let frame = model.region_layout();
    let region = frame.region(TerminalSize::new(1000, 600));

    assert_eq!(frame.dock, DockSide::Bottom);
    assert_eq!(
        (region.y, region.height, region.text_y, region.text_height),
        (50.0, 550.0, 0.0, 34.0)
    );
}

#[test]
fn should_give_a_collapsed_region_s_height_to_the_text_area_beside_its_bar() {
    let regions = ["Top", "Bottom"].map(|dock| {
        let region = create_region_layout(dock, 0.0, 10.0).collapsed_region_for(400.0, 300.0);

        (region.y, region.height, region.text_y, region.text_height)
    });

    assert_eq!(regions, [(0.0, 0.0, 16.0, 284.0), (300.0, 0.0, 0.0, 284.0)]);
    assert_eq!(
        RegionLayout::new().collapsed_region_for(400.0, 300.0),
        RegionLayout::new().region_for(400.0, 300.0)
    );
}

#[test]
fn should_fit_a_scene_into_a_smaller_terminal_at_its_aspect_ratio_with_the_same_pixels() {
    let layout = create_region_layout("Top", 0.0, 10.0);
    let fitted = layout.fit_to(100.0, 300.0);
    let (scene, fitted_scene) = (
        layout.scene.as_ref().expect("a scene"),
        fitted.scene.as_ref().expect("a fitted scene"),
    );
    let pixels = fitted_scene.pixels(|_| vec![Rgba::TRANSPARENT; 5000]);

    assert_eq!(
        (fitted_scene.area, fitted_scene.scale),
        (
            SceneRectangle {
                x: 0.0,
                y: 32.0,
                width: 100,
                height: 50,
            },
            1.0
        )
    );
    assert_eq!(fitted.region_for(100.0, 300.0).height, 110.0);
    assert!(Arc::ptr_eq(
        &pixels,
        &scene.pixels(|_| unreachable!("the fitted scene's pixels"))
    ));
    assert_eq!(layout.fit_to(1000.0, 1000.0), layout);
}

#[test]
fn should_center_a_fitted_scene_across_a_wider_terminal() {
    let fitted = create_region_layout("Bottom", 0.0, 10.0).fit_to(400.0, 105.0);
    let scene = fitted.scene.as_ref().expect("a fitted scene");
    let region = fitted.region_for(400.0, 105.0);

    assert_eq!((scene.area.x, scene.area.y, scene.scale), (150.0, 5.0, 1.0));
    assert_eq!((region.y, region.height), (50.0, 55.0));
}

#[test]
fn should_clip_huge_lines_before_pixel_work() {
    let mut model = SceneModel::default();

    for command in create_commands(&json!([
        {"Palette": {"first": 0, "colors": [0xffff_ffff_u32, 0xff00_00ff_u32]}},
        {"Image": {"image": 1, "width": 8, "height": 1, "hasPivot": false, "pivot": {"x": 0.0, "y": 0.0}, "pixels": vec![0; 8]}},
    ])) {
        model.apply(&command).expect("an image command");
    }

    let start = std::time::Instant::now();

    model
        .apply(&create_command(&json!({"LineBatch": {"image": 1, "lines": [{"x0": -2_000_000_000, "y0": 0, "x1": 2_000_000_000, "y1": 0, "color": 1}]}})))
        .expect("a clipped line");

    assert!(
        start.elapsed() < std::time::Duration::from_secs(1),
        "huge line took {:?}",
        start.elapsed()
    );
}

#[test]
fn should_retain_the_shown_frame_when_objects_change_afterwards() {
    let mut model = SceneModel::default();

    for command in create_commands(&json!([
        {"Palette": {"first": 0, "colors": [0xff00_00ff_u32, 0x00ff_00ff_u32]}},
        {"Image": {"image": 1, "width": 1, "height": 1, "hasPivot": false, "pivot": {"x": 0.0, "y": 0.0}, "pixels": [0]}},
        {"Scene": {"kind": "Flat", "area": {"x": 0, "y": 0, "width": 4, "height": 4}, "scale": 1.0, "background": 255}},
        {"Sprite": {"object": 1, "image": 1, "source": {"x": 0, "y": 0, "width": 1, "height": 1}, "hasPivot": true, "pivot": {"x": 0.0, "y": 0.0}, "placement": {"x": 0.0, "y": 0.0, "rotation": 0.0, "scaleX": 1.0, "scaleY": 1.0}, "order": 0}},
        {"Show": {}},
        {"Place": {"object": 1, "x": 2.0, "y": 2.0}},
        {"Frame": {"image": 1, "pixels": [1]}},
    ])) {
        model.apply(&command).expect("a scene command");
    }

    let frame = model.region_layout().scene.expect("a shown frame");

    assert_eq!(frame.objects[0].object.placement.x, 0.0);
    assert_eq!(frame.images[&1].colors[0], Rgba::from_rgba(0xff00_00ff));
}

#[test]
fn should_retain_the_layer_scroll_and_sharpness_of_an_object_changed_after_a_show() {
    let mut model = SceneModel::default();

    for command in create_commands(&json!([
        {"Scene": {"kind": "Flat", "area": {"x": 0, "y": 0, "width": 8, "height": 8}, "scale": 1.0, "background": 255}},
        {"Text": {"object": 1, "text": "a", "size": 8, "color": 0xffff_ffff_u32, "isSharp": true, "placement": {"x": 0.0, "y": 0.0, "rotation": 0.0, "scaleX": 1.0, "scaleY": 1.0}, "order": 0}},
        {"Layer": {"object": 1, "isScreen": true}},
        {"Scroll": {"object": 1, "x": 0.5, "y": 0.0}},
        {"Show": {}},
        {"SetText": {"object": 1, "text": "b"}},
        {"Show": {}},
    ])) {
        model.apply(&command).expect("a scene command");
    }

    let frame = model.region_layout().scene.expect("a shown frame");
    let object = &frame.objects[0].object;

    assert!(object.is_screen);
    assert_eq!(object.scroll, Point { x: 0.5, y: 0.0 });
    assert_eq!(
        object.content,
        ObjectContent::Text {
            text: "b".to_owned(),
            size: 8,
            color: Rgba::from_rgba(0xffff_ffff),
            is_sharp: true,
        }
    );
}

#[test]
fn should_keep_the_frame_at_a_show_after_which_nothing_changed() {
    let mut model = SceneModel::default();
    let show = |model: &mut SceneModel| {
        model.apply(&Command::Show).expect("a show");

        model.region_layout().scene.expect("a shown frame")
    };

    for command in create_commands(&json!([
        {"Scene": {"kind": "Level", "area": {"x": 0, "y": 0, "width": 4, "height": 4}, "scale": 1.0, "background": 255}},
    ])) {
        model.apply(&command).expect("a scene command");
    }

    let frame = show(&mut model);

    model
        .apply(&Command::Dock {
            side: DockSide::Top,
        })
        .expect("a dock");

    assert!(Arc::ptr_eq(&frame, &show(&mut model)));

    model
        .apply(&Command::Flash { color: 0xff00_0080 })
        .expect("a flash");

    assert!(!Arc::ptr_eq(&frame, &show(&mut model)));
}

#[test]
fn should_refuse_objects_past_the_object_limit() {
    let mut model = SceneCommand::create_model();

    for object in 0..u32::try_from(SceneModel::OBJECT_LIMIT).expect("a small limit") {
        model
            .apply(&SceneCommand::create_segment(object, 0))
            .expect("an object within the limit");
    }

    assert_eq!(
        model.apply(&SceneCommand::create_text(4096)),
        Err(CommandError::ObjectLimit),
        "a new object"
    );
    model
        .apply(&SceneCommand::create_text(0))
        .expect("a replacement within the limit");
    assert_eq!(
        CommandError::ObjectLimit.to_string(),
        "a terminal has at most 4096 objects"
    );
}

#[test]
fn should_refuse_shapes_past_the_triangle_limit() {
    let mut model = SceneCommand::create_model();
    // A rectangle with an outline has 2 + 8 triangles.
    let rectangle = |object: u32| Command::Rectangle {
        object,
        area: ShapeArea {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        },
        fill: 0xff00_00ff,
        outline: 0xffff_ffff,
        outline_width: 0.25,
        placement: SceneCommand::IDENTITY,
        order: 0,
    };

    for object in 0..2000 {
        model
            .apply(&rectangle(object))
            .expect("triangles within the limit");
    }

    assert_eq!(
        model.apply(&SceneCommand::create_segment(2000, 0)),
        Err(CommandError::TriangleLimit)
    );
    model
        .apply(&SceneCommand::create_segment(0, 0))
        .expect("a replacement with fewer triangles");
    model
        .apply(&SceneCommand::create_segment(2000, 0))
        .expect("the triangles the replacement freed");
    assert_eq!(
        CommandError::TriangleLimit.to_string(),
        "the scene would use more than 20000 triangles"
    );
}

#[test]
fn should_refuse_images_scenes_and_tiles_past_the_memory_limit() {
    let mut model = SceneModel::default();

    model.apply(&create_wide_palette()).expect("a palette");

    // 13,421,771 pixels of 5 bytes and 3 of 6, one byte below the limit.
    for id in 0..12 {
        model
            .apply(&create_image(id, 1024, 1024, 0))
            .expect("images within the limit");
    }

    model
        .apply(&create_image(12, 1024, 819, 0))
        .expect("an image");
    model.apply(&create_image(13, 201, 1, 0)).expect("an image");
    model
        .apply(&create_image(14, 3, 1, 256))
        .expect("a wide image");
    assert_eq!(model.memory(), SceneModel::MEMORY_LIMIT - 1);
    assert_eq!(
        model.apply(&create_image(15, 1, 1, 0)),
        Err(CommandError::MemoryLimit(SceneModel::MEMORY_LIMIT))
    );
    assert_eq!(
        model.apply(&Command::Scene {
            kind: SceneKind::Flat,
            area: SceneRectangle {
                x: 0.0,
                y: 0.0,
                width: 1,
                height: 1,
            },
            scale: 1.0,
            background: 0,
        }),
        Err(CommandError::MemoryLimit(SceneModel::MEMORY_LIMIT))
    );
    assert_eq!(
        CommandError::MemoryLimit(SceneModel::MEMORY_LIMIT).to_string(),
        "images and the scene would use more than 67108864 bytes"
    );
}

#[test]
fn should_count_one_byte_per_index_below_256_and_no_shades_until_a_shaded_drawing() {
    let mut model = SceneModel::default();

    model.apply(&create_wide_palette()).expect("a palette");
    model
        .apply(&create_image(1, 10, 10, 255))
        .expect("an image");
    model.apply(&create_image(2, 10, 10, 0)).expect("an image");
    model
        .apply(&create_blit(2, 1, u8::MAX))
        .expect("an unshaded blit");

    let image = model.image(2).expect("an image");

    assert!(!image.is_wide());
    assert!(!image.has_shades());
    assert_eq!(model.memory(), 2 * 100 * 5);
}

#[test]
fn should_widen_the_indices_at_the_first_index_of_256_or_more() {
    let mut model = SceneModel::default();

    model.apply(&create_wide_palette()).expect("a palette");
    model.apply(&create_image(1, 10, 10, 0)).expect("an image");
    model
        .apply(&Command::Fill {
            image: 1,
            area: Area {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            color: 255,
        })
        .expect("a fill below 256");
    assert_eq!(model.memory(), 100 * 5);
    model
        .apply(&Command::Fill {
            image: 1,
            area: Area {
                x: 9,
                y: 9,
                width: 1,
                height: 1,
            },
            color: 256,
        })
        .expect("a fill of 256");
    assert!(model.image(1).expect("an image").is_wide());
    assert_eq!(model.memory(), 100 * 6);
    model.apply(&create_image(2, 10, 10, 0)).expect("an image");
    model
        .apply(&create_blit(2, 1, u8::MAX))
        .expect("a blit from a wide image");
    assert!(model.image(2).expect("an image").is_wide());
    assert_eq!(model.memory(), 2 * 100 * 6);
    model
        .apply(&create_image(1, 10, 10, 0))
        .expect("a narrow replacement");
    assert_eq!(model.memory(), 100 * 5 + 100 * 6);
}

#[test]
fn should_count_a_shade_per_pixel_from_the_first_shaded_drawing() {
    let mut model = SceneModel::default();

    model.apply(&create_wide_palette()).expect("a palette");

    for id in 1..=3 {
        model.apply(&create_image(id, 10, 10, 1)).expect("an image");
    }

    model.apply(&create_blit(2, 1, 128)).expect("a shaded blit");
    assert!(model.image(2).expect("an image").has_shades());
    assert_eq!(model.memory(), 3 * 100 * 5 + 100);
    model
        .apply(&create_blit(3, 2, u8::MAX))
        .expect("a blit from a shaded image");
    assert!(model.image(3).expect("an image").has_shades());
    assert_eq!(model.memory(), 3 * 100 * 5 + 2 * 100);
}

#[test]
fn should_refuse_a_widening_or_shading_past_the_memory_limit() {
    let mut model = SceneModel::default();

    model.apply(&create_wide_palette()).expect("a palette");

    // 13,422,060 pixels of 5 bytes and 698,372 of 6, two bytes below the limit.
    for id in 0..12 {
        model
            .apply(&create_image(id, 1024, 1024, 0))
            .expect("images within the limit");
    }

    for (id, width, height, index) in [
        (12, 1024, 682, 256),
        (13, 2, 1, 0),
        (14, 812, 1, 0),
        (15, 4, 1, 256),
    ] {
        model
            .apply(&create_image(id, width, height, index))
            .expect("an image");
    }

    assert_eq!(model.memory(), SceneModel::MEMORY_LIMIT - 2);
    model
        .apply(&create_blit(13, 0, 128))
        .expect("2 shade bytes");
    assert_eq!(model.memory(), SceneModel::MEMORY_LIMIT);
    assert_eq!(
        model.apply(&create_blit(13, 12, u8::MAX)),
        Err(CommandError::MemoryLimit(SceneModel::MEMORY_LIMIT))
    );
    assert!(!model.image(13).expect("an image").is_wide());
    assert_eq!(
        model.apply(&create_blit(0, 0, 128)),
        Err(CommandError::MemoryLimit(SceneModel::MEMORY_LIMIT))
    );
    assert!(!model.image(0).expect("an image").has_shades());
}

fn create_wide_palette() -> Command {
    Command::Palette {
        first: 0,
        colors: vec![0xff00_00ff; 300],
    }
}

fn create_image(image: u32, width: u32, height: u32, index: u16) -> Command {
    Command::Image {
        image,
        width,
        height,
        has_pivot: false,
        pivot: Point { x: 0.0, y: 0.0 },
        pixels: vec![index; width as usize * height as usize],
    }
}

const fn create_blit(image: u32, source: u32, shade: u8) -> Command {
    let pixel = Area {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };

    Command::Blit {
        image,
        source,
        area: pixel,
        source_area: pixel,
        shade,
    }
}

#[test]
fn should_name_the_variant_of_every_scene_command() {
    assert_eq!(Command::Show.index(), 27);
    assert_eq!(Command::Show.name(), "show");
    assert_eq!(
        Command::find_name(45),
        Some("destroy_object"),
        "the last variant of this version"
    );
}

#[test]
fn should_follow_the_image_pivot_unless_the_object_has_its_own() {
    let source = Area {
        x: 2,
        y: 1,
        width: 4,
        height: 4,
    };
    let own = Point { x: 0.5, y: 3.0 };
    let image_pivot = Some(Point { x: 4.0, y: 5.5 });
    let sprite = ObjectContent::Sprite {
        image: 1,
        source,
        pivot: own,
        has_pivot: false,
    };
    let billboard = ObjectContent::Billboard {
        image: 1,
        source,
        pivot: own,
        has_pivot: true,
        z: 0.0,
    };

    assert_eq!(sprite.pivot(image_pivot), Point { x: 2.0, y: 4.5 });
    assert_eq!(sprite.pivot(None), own, "an image without a pivot");
    assert_eq!(billboard.pivot(image_pivot), own, "a pivot of its own");
}
