use greybel_io::{Output, TextScreen};
use greybel_terminal_extension::{
    Area, Command, CommandBatch, DockSide, MeshTriangle, MeshVertex, Placement, Point, SceneKind,
    SceneRectangle, ShapeArea,
};

use crate::support::text_screen::print;

pub const PLACEMENT: Placement = Placement {
    x: 2.0,
    y: 1.0,
    rotation: 0.0,
    scale_x: 1.0,
    scale_y: 1.0,
};

pub const AREA: Area = Area {
    x: 0,
    y: 0,
    width: 2,
    height: 2,
};

pub fn create_images() -> Vec<Command> {
    let mut colors: Vec<u32> = (0..300).map(|index| 0x1020_30ff + index).collect();

    colors[2] = 0x00ff_0080;

    vec![
        Command::Palette { first: 0, colors },
        Command::Image {
            image: 1,
            width: 2,
            height: 2,
            has_pivot: false,
            pivot: Point { x: 0.0, y: 0.0 },
            pixels: vec![0, 1, 1, 0],
        },
        Command::Image {
            image: 2,
            width: 2,
            height: 2,
            has_pivot: true,
            pivot: Point { x: 1.0, y: 1.0 },
            pixels: vec![299, 0, 0, 1],
        },
        Command::Patch {
            image: 2,
            area: Area {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            pixels: vec![3],
        },
        Command::Image {
            image: 3,
            width: 1,
            height: 1,
            has_pivot: false,
            pivot: Point { x: 0.0, y: 0.0 },
            pixels: vec![200],
        },
        Command::Image {
            image: 4,
            width: 2,
            height: 2,
            has_pivot: false,
            pivot: Point { x: 0.0, y: 0.0 },
            pixels: vec![0, 2, 1, 0],
        },
        Command::Blit {
            image: 2,
            source: 4,
            area: AREA,
            source_area: AREA,
            shade: 128,
        },
        Command::Palette {
            first: 0,
            colors: vec![0xff00_00ff, 0x00ff_00ff, 0x0000_ffff, 0xffff_ffff],
        },
    ]
}

pub fn create_flat_objects() -> [Command; 6] {
    [
        Command::Sprite {
            object: 1,
            image: 1,
            source: AREA,
            has_pivot: false,
            pivot: Point { x: 0.0, y: 0.0 },
            placement: PLACEMENT,
            order: 2,
        },
        Command::Rectangle {
            object: 2,
            area: ShapeArea {
                x: 0.0,
                y: 0.0,
                width: 3.0,
                height: 2.0,
            },
            fill: 0xff00_00ff,
            outline: 0x00ff_00ff,
            outline_width: 1.0,
            placement: PLACEMENT,
            order: -1,
        },
        Command::Circle {
            object: 3,
            center: Point { x: 4.0, y: 4.0 },
            radius: 2.0,
            fill: 0x0000_ffff,
            outline: 0,
            outline_width: 0.0,
            placement: PLACEMENT,
            order: 0,
        },
        Command::Segment {
            object: 4,
            x0: 0.0,
            y0: 0.0,
            x1: 5.0,
            y1: 3.0,
            color: 0xffff_ffff,
            width: 1.0,
            placement: PLACEMENT,
            order: 1,
        },
        Command::Text {
            object: 5,
            text: "score".to_owned(),
            size: 8,
            color: 0xffff_00ff,
            is_sharp: true,
            placement: PLACEMENT,
            order: 3,
        },
        Command::Tilemap {
            object: 6,
            image: 2,
            tile_width: 1,
            tile_height: 1,
            columns: 2,
            rows: 1,
            tiles: vec![0, 3],
            placement: PLACEMENT,
            order: 4,
        },
    ]
}

pub fn create_flat_scene() -> Vec<Command> {
    let mut commands = create_images();

    commands.push(Command::Scene {
        kind: SceneKind::Flat,
        area: SceneRectangle {
            x: 3.0,
            y: 4.0,
            width: 16,
            height: 8,
        },
        scale: 2.0,
        background: 0x0000_00ff,
    });
    commands.extend(create_flat_objects());
    commands.extend([
        Command::Tint {
            object: 1,
            color: 0x8080_80ff,
        },
        Command::Visibility {
            object: 4,
            is_visible: false,
        },
        Command::Layer {
            object: 5,
            is_screen: true,
        },
        Command::Scroll {
            object: 6,
            x: 0.5,
            y: 0.25,
        },
        Command::Flash { color: 0xff00_0040 },
        Command::Show,
        Command::Dock {
            side: DockSide::Bottom,
        },
        Command::ScrollLock { is_locked: true },
        Command::Resize {
            width: 800,
            height: 500,
        },
    ]);

    commands
}

pub fn create_space_scene() -> Vec<Command> {
    let mut commands = create_images();
    let corner = |x: f64, y: f64| MeshVertex {
        x,
        y,
        z: 0.0,
        u: x,
        v: y,
    };

    commands.extend([
        Command::Scene {
            kind: SceneKind::Space,
            area: SceneRectangle {
                x: 0.0,
                y: 0.0,
                width: 32,
                height: 16,
            },
            scale: 1.0,
            background: 0x0000_00ff,
        },
        Command::LevelCamera {
            x: 1.0,
            y: 2.0,
            z: 0.5,
            angle: 30.0,
            pitch: 5.0,
            field_of_view: 70.0,
            shift: 1.0,
        },
        Command::Fade {
            distance: 64.0,
            level: 32,
        },
        Command::Flash { color: 0xff00_0040 },
        Command::Wall {
            object: 1,
            image: 1,
            x0: 4.0,
            y0: -2.0,
            x1: 4.0,
            y1: 2.0,
            bottom: 0.0,
            top: 2.0,
            u: 0.5,
            v: 0.0,
            light: 200,
        },
        Command::Plane {
            object: 2,
            image: 2,
            points: vec![
                Point { x: 0.0, y: 0.0 },
                Point { x: 4.0, y: 0.0 },
                Point { x: 4.0, y: 4.0 },
            ],
            z: 0.0,
            u: 0.0,
            v: 0.0,
            light: 255,
        },
        Command::Billboard {
            object: 3,
            image: 2,
            source: AREA,
            has_pivot: false,
            pivot: Point { x: 0.0, y: 0.0 },
            x: 3.0,
            y: 0.0,
            z: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            light: 128,
        },
        Command::Background {
            object: 4,
            image: 1,
            turn_width: 64,
            top: 0.0,
        },
        Command::Mesh {
            object: 5,
            image: 1,
            vertices: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)],
            triangles: vec![MeshTriangle { a: 0, b: 1, c: 2 }],
            x: 6.0,
            y: 0.0,
            z: 1.0,
            yaw: 45.0,
            pitch: 10.0,
            roll: 5.0,
            scale: 2.0,
            light: 255,
        },
        Command::Show,
    ]);

    commands
}

pub fn create_screen(commands: &[Command]) -> TextScreen {
    let mut screen = TextScreen::default();

    print(&mut screen, "before the clear", false);
    print(&mut screen, &CommandBatch::write_commands(commands), false);
    screen.clear();
    print(&mut screen, "first", false);
    print(&mut screen, "second", false);

    screen
}

pub fn read_commands(screen: &TextScreen) -> Vec<Command> {
    screen
        .to_output()
        .iter()
        .filter_map(|output| match output {
            Output::Print { text, .. } => CommandBatch::read_commands(text),
            Output::Clear => None,
        })
        .flatten()
        .map(|command| command.expect("a valid command"))
        .collect()
}

pub fn replay(screen: &TextScreen) -> TextScreen {
    let mut copy = TextScreen::default();

    copy.apply(&screen.to_output());

    copy
}

pub fn create_frame_changes() -> [Command; 8] {
    [
        Command::Palette {
            first: 1,
            colors: vec![0x8040_20ff],
        },
        Command::Layer {
            object: 6,
            is_screen: true,
        },
        Command::Scroll {
            object: 1,
            x: 0.0,
            y: 2.0,
        },
        Command::Flash { color: 0 },
        Command::Place {
            object: 1,
            x: 9.0,
            y: 8.0,
        },
        Command::Patch {
            image: 2,
            area: AREA,
            pixels: vec![3, 3, 3, 3],
        },
        Command::SceneArea {
            area: SceneRectangle {
                x: 5.0,
                y: 6.0,
                width: 16,
                height: 8,
            },
            scale: 1.25,
        },
        Command::Camera {
            x: 4.0,
            y: 3.0,
            zoom: 2.0,
        },
    ]
}
