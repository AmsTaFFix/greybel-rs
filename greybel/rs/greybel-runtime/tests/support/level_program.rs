use greybel_terminal_extension::{Command, CommandBatch};

pub struct LevelProgram;

impl LevelProgram {
    pub fn create_level(camera: &str, flash: &str) -> String {
        format!(
            r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["00000000", "a03020", "c8c0b0", "6a4a2a", "b08850", "3a8a3a", "1f5a2a", "4870c0", "90b8e8", "f0d040", "3050d0", "f0f0f0"])
checker = function(width, height, block, first, second)
	pixels = []
	for y in range(0, height - 1)
		for x in range(0, width - 1)
			if (floor(x / block) + floor(y / block)) % 2 == 0 then pixels.push(first) else pixels.push(second)
		end for
	end for
	return scene.encode(pixels)
end function
bricks = scene.Image.create(16, 16, checker(16, 16, 8, 1, 2))
wood = scene.Image.create(16, 16, checker(16, 16, 4, 3, 4))
grass = scene.Image.create(16, 16, checker(16, 16, 8, 5, 6))
tiles = scene.Image.create(16, 16, checker(16, 16, 8, 4, 3))
sky_pixels = []
for y in range(0, 23)
	for x in range(0, 63)
		if x >= 10 and x < 14 and y >= 4 and y < 8 then
			sky_pixels.push(9)
		else if y < 12 then
			sky_pixels.push(8)
		else
			sky_pixels.push(7)
		end if
	end for
end for
sky = scene.Image.create(64, 24, scene.encode(sky_pixels))
imp = scene.Image.create(8, 16, scene.encode([0, 0, 10, 10, 10, 10, 0, 0, 0, 10, 11, 10, 10, 11, 10, 0, 0, 10, 9, 10, 10, 9, 10, 0, 0, 0, 10, 10, 10, 10, 0, 0] + [10] * 64 + [0, 10, 10, 0, 0, 10, 10, 0] * 4))
level = scene.Level.create(160, 20, 160, 100, 2, "000000")
level.add_background(sky, 256)
level.add_wall(0, -128, 256, -128, 0, 96, bricks, 0, 0, 255)
level.add_wall(256, -128, 256, 128, 0, 96, bricks, 0, 0, 200)
level.add_wall(256, 128, 0, 128, 0, 96, wood, 0, 0, 160)
level.add_wall(0, 128, 0, -128, 0, 96, bricks, 0, 0, 220)
for side in [[128, -16, 160, -16], [160, -16, 160, 16], [160, 16, 128, 16], [128, 16, 128, -16]]
	level.add_wall(side[0], side[1], side[2], side[3], 0, 96, wood, 0, 0, 180)
end for
level.add_plane([[0, -128], [256, -128], [256, 128], [0, 128]], 0, grass, 0, 0, 200)
level.add_plane([[0, -128], [128, -128], [128, 128], [0, 128]], 96, tiles, 0, 0, 140)
level.add_billboard(imp, 200, -60, 0, 2)
level.add_billboard(imp, 90, 70, 0, 2, null, null, null, 120)
ghost = level.add_billboard(imp, 220, 40, 0, 2)
ghost.tint("c0c0ffc0")
level.fade(384, 64)
level.camera.move({camera})
level.flash("{flash}")
level.show
wait(1)
"#
        )
    }

    pub fn create_space(camera: &str) -> String {
        Self::create_level(camera, "00000000")
            .replace(
                "level = scene.Level.create(",
                "level = scene.Space.create(",
            )
            .replace(
                "level.fade(384, 64)",
                r#"crate = scene.Image.create(8, 8, scene.encode(([1] * 4 + [2] * 4) * 4 + ([10] * 4 + [9] * 4) * 4))
faces = [[[1, -1, 1], [1, 1, 1], [1, 1, -1], [1, -1, -1]], [[-1, 1, 1], [-1, -1, 1], [-1, -1, -1], [-1, 1, -1]], [[-1, -1, 1], [1, -1, 1], [1, -1, -1], [-1, -1, -1]], [[1, 1, 1], [-1, 1, 1], [-1, 1, -1], [1, 1, -1]], [[-1, -1, 1], [-1, 1, 1], [1, 1, 1], [1, -1, 1]], [[-1, 1, -1], [-1, -1, -1], [1, -1, -1], [1, 1, -1]]]
corners = [[0, 0], [8, 0], [8, 8], [0, 8]]
cube_vertices = []
cube_triangles = []
for face in faces
	start = cube_vertices.len
	for corner in range(0, 3)
		cube_vertices.push([face[corner][0] * 12, face[corner][1] * 12, face[corner][2] * 12, corners[corner][0], corners[corner][1]])
	end for
	cube_triangles.push([start, start + 1, start + 2])
	cube_triangles.push([start, start + 2, start + 3])
end for
level.add_mesh(cube_vertices, cube_triangles, crate, 96, -40, 30, 30, 20, 10)
level.add_mesh(cube_vertices, cube_triangles, crate, 176, 8, 12, -15, 0, 0, 1, 180)
level.fade(384, 64)"#,
            )
    }

    pub fn create_screen_level(kind: &str, camera: &str, flash: &str) -> String {
        Self::create_level(camera, flash)
            .replace(
                "level = scene.Level.create(160, 20, 160, 100, 2, \"000000\")",
                &format!("level = {kind}.create(160.5, 20.5, 160, 100, 2, \"000000\")"),
            )
            .replace(
                "level.add_background(sky, 256)",
                r#"imp.set_pivot(4, 13)
step = scene.Image.create(8, 16, scene.encode([0, 0, 9, 9, 9, 9, 0, 0] * 4 + [9] * 64 + [9, 9, 0, 0, 0, 0, 9, 9] * 4), 2, 16)
level.add_background(sky, 256)"#,
            )
            .replace(
                "ghost.tint(\"c0c0ffc0\")",
                r#"ghost.tint("c0c0ffc0")
ghost.set_image(step)
level.screen.add_rectangle(0, 80, 160, 20, "3a3a3a", "c8c0b0", 1)
level.screen.add_text("AMMO 50", 4, 84, 8, "f0d040")
figure = level.screen.add_sprite(imp, 120, 96)
figure.set_order(1)
level.screen.add_line(60, 90, 100, 86, "3a8a3a", 2)
level.screen.add_rectangle(130, 4, 26, 16, "3050d080")
figure.x = 124
level.place([figure])"#,
            )
    }

    pub fn create_grid(body: &str) -> String {
        format!(
            r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["00000000", "a03020", "c8c0b0", "3a8a3a", "1f5a2a", "4870c0", "3050d0", "f0d040"])
pattern = function(first, second)
	pixels = []
	for y in range(0, 15)
		for x in range(0, 15)
			if (floor(x / 8) + floor(y / 8)) % 2 == 0 then pixels.push(first) else pixels.push(second)
		end for
	end for
	return scene.encode(pixels)
end function
bricks = scene.Image.create(16, 16, pattern(1, 2))
grass = scene.Image.create(16, 16, pattern(3, 4))
sky = scene.Image.create(16, 8, scene.encode([5] * 128))
imp = scene.Image.create(8, 16, scene.encode([0, 6, 6, 6, 6, 6, 6, 0] * 8 + [6, 7, 6, 6, 6, 6, 7, 6] * 8))
level = scene.Level.create(0, 0, 320, 200, 1, "000000")
level.add_background(sky, 256)
add_line = function(x0, y0, x1, y1)
	mx = (x0 + x1) / 2
	my = (y0 + y1) / 2
	dx = (x1 - x0) / 128 * 24
	dy = (y1 - y0) / 128 * 24
	level.add_wall(x0, y0, mx - dx, my - dy, 0, 96, bricks)
	level.add_wall(mx + dx, my + dy, x1, y1, 0, 96, bricks)
end function
for row in range(0, 4)
	for column in range(0, 9)
		add_line(column * 128, row * 128, column * 128 + 128, row * 128)
	end for
end for
for column in range(0, 10)
	for row in range(0, 3)
		add_line(column * 128, row * 128, column * 128, row * 128 + 128)
	end for
end for
for pillar in [[320, 192], [704, 64], [960, 320]]
	x = pillar[0]
	y = pillar[1]
	for side in [[0, 0, 32, 0], [32, 0, 32, 32], [32, 32, 0, 32], [0, 32, 0, 0]]
		level.add_wall(x + side[0], y + side[1], x + side[2], y + side[3], 0, 96, bricks, 0, 0, 180)
	end for
end for
for row in range(0, 3)
	for column in range(0, 9)
		x = column * 128
		y = row * 128
		level.add_plane([[x, y], [x + 128, y], [x + 128, y + 128], [x, y + 128]], 0, grass, 0, 0, 160 + (row * 10 + column) % 4 * 30)
	end for
end for
imps = []
for i in range(0, 19)
	imps.push(level.add_billboard(imp, 64 + i * 56, 64 + (i % 4) * 128, 0, 3))
end for
level.fade(512, 32)
level.camera.move(64, 64, 41, 0)
level.show
wait(0.5)
median = function(samples)
	sorted = samples[:]
	sorted.sort
	return sorted[floor(sorted.len / 2)]
end function
{body}
"#
        )
    }

    pub fn list_place_line_lengths(log: &[String]) -> Vec<(String, usize)> {
        let mut lengths: Vec<(String, usize)> = Vec::new();

        for line in log.iter().flat_map(|text| text.lines()) {
            let Some(commands) = CommandBatch::read_commands(line) else {
                continue;
            };
            let commands: Vec<Command> = commands.into_iter().filter_map(Result::ok).collect();
            let has_camera = commands
                .iter()
                .any(|command| matches!(command, Command::LevelCamera { .. }));

            for command in &commands {
                let (kind, count) = match command {
                    Command::PlaceBatch { places } => ("FLAT", places.len()),
                    Command::LevelPlaceBatch { places } if has_camera && places.len() == 20 => {
                        ("LEVEL", 0)
                    }
                    Command::LevelPlaceBatch { places } => ("BILLBOARD", places.len()),
                    Command::SpacePlaceBatch { places } => ("MESH", places.len()),
                    _ => continue,
                };
                let name = if count == 0 {
                    format!("{kind}_FRAME")
                } else {
                    format!("{kind}_{count}")
                };

                if matches!(count, 0 | 50 | 200) && !lengths.iter().any(|(other, _)| *other == name)
                {
                    lengths.push((name, line.chars().count()));
                }
            }
        }

        lengths
    }
}
