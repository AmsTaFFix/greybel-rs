# Greybel libraries

Greybel ships GreyScript modules that a program imports by name instead of by path: `greybel:util`, `greybel:terminal` and `greybel:scene`, and `greybel:admin` in the simulator. The first three use Greybel's [terminal extension](#guide-terminal-extension). A build copies them into its output like any other `#import`, so the program runs in any Grey Hack and needs no files in the game.

```
#import greybel from "greybel:util"
#import term from "greybel:terminal"
#import scene from "greybel:scene"
```

The Greybel libraries tab documents every function and type: [greybel:util](#GREYBEL:UTIL), [greybel:terminal](#GREYBEL:TERMINAL), [greybel:scene](#GREYBEL:SCENE) and [greybel:admin](#GREYBEL:ADMIN). Hover, completion and checks know them too. A project that turns off types or classes in `greybel.json` can still import them.

## Availability

[greybel.init](#GREYBEL:UTIL_INIT) returns 1 when the terminal has the extension and 0 otherwise. With the extension it returns within one frame; without it, Grey Hack shows "Press any key to continue" and `init` returns 0 once the player presses a key, so call it once at start, before anything else requests input. Later calls return the same result. Select the renderer from it:

```
#import greybel from "greybel:util"

draw_with_scene = function()
    print "scene"
end function

draw_with_text = function()
    print "text"
end function

if greybel.init then
    draw_with_scene
else
    draw_with_text
end if
```

Call scene and terminal functions only after `init` returned 1: without the extension their commands show as text. [Players without the extension](#guide-terminal-extension-players-without-the-extension) describes the fallback.

With the extension, `init` replaces `print`, `poll_input`, `user_input`, `clear_screen` and `wait` in every file with the library's versions, which preserve printed text and drawing in order and add the input and state handling below. A built-in read with `@` before `init`, such as `f = @print`, stays the built-in.

A command that fails prints a line such as `terminal extension: command 3 (sprite): there is no image 7` and changes nothing; the other commands still run, and [term.state](#GREYBEL:TERMINAL_STATE) counts the failures.

## greybel:util

- [greybel.init](#GREYBEL:UTIL_INIT)`(): number`: 1 with the terminal extension, else 0.
- [greybel.poll_input](#GREYBEL:UTIL_POLL_INPUT)`(): string`: after `greybel.init` it is `poll_input`: the oldest unread key press, else the latest key still down, else `""`.
- [greybel.key_history](#GREYBEL:UTIL_KEY_HISTORY)`(): list<KeyHistoryEntry>`: the presses `poll_input` didn't return yet, each with its `key` and its `age` in milliseconds; each press is returned once.
- [greybel.active_keys](#GREYBEL:UTIL_ACTIVE_KEYS)`(): list<string>`: the keys down now, oldest press first, such as `["w", "LeftArrow"]`; `[]` without the extension.
- [greybel.is_key_active](#GREYBEL:UTIL_IS_KEY_ACTIVE)`(key: string): number`: 1 when `key` is down.
- [greybel.flush](#GREYBEL:UTIL_FLUSH)`()`: sends the scene and image changes made so far without waiting for the next `show`, such as the images created while loading, so the first frame carries only its own changes.
- [greybel.version](#GREYBEL:UTIL_VERSION)`(): number|null`: the terminal's extension version after `greybel.init`, 0 without the extension.
- [greybel.Transaction](#TRANSACTION) and [greybel.upload](#GREYBEL:UTIL_UPLOAD)`(pack)`: commands that run together or not at all, and the upload of packed images (section Transactions and uploads).
- [greybel.on](#GREYBEL:UTIL_ON)`(name, callback)` and [greybel.off](#GREYBEL:UTIL_OFF)`(name, callback)`: add and remove a callback for the events `"upload"`, `"transaction"` and `"wait"` (section Events).
- [greybel.disable_snapshot_sections](#GREYBEL:UTIL_DISABLE_SNAPSHOT_SECTIONS)`(sections)` and [greybel.enable_snapshot_sections](#GREYBEL:UTIL_ENABLE_SNAPSHOT_SECTIONS)`(sections)`: turn off and on what the terminal reports (section Snapshot sections).

## greybel:terminal

- [term.state](#GREYBEL:TERMINAL_STATE)`(): TerminalState|null`: the terminal's sizes, dock side, scene memory, failed commands, truncated updates and missed key presses, without waiting; null without the extension.
- [term.size](#GREYBEL:TERMINAL_SIZE)`(): TerminalSize|null`: the window's usable `width` and `height` in pixels, a [TerminalSize](#TERMINALSIZE); right after `term.resize`, `term.maximize` or `term.restore` it waits until the window's animation ends.
- [term.text_size](#GREYBEL:TERMINAL_TEXT_SIZE)`(): TerminalSize|null`: the area left for printed lines beside the scene's region and its 16-pixel bar.
- [term.resize](#GREYBEL:TERMINAL_RESIZE)`(width, height)`: resizes the window so its text area has that size, limited to the screen.
- [term.maximize](#GREYBEL:TERMINAL_MAXIMIZE)`()` and [term.restore](#GREYBEL:TERMINAL_RESTORE)`()`: maximize the window or restore it.
- [term.move](#GREYBEL:TERMINAL_MOVE)`(x, y)`: moves the window to that position on the desktop.
- [term.title](#GREYBEL:TERMINAL_TITLE)`(text)`: sets the window's title, one line, a line break showing as a space.
- [term.dock](#GREYBEL:TERMINAL_DOCK)`(side)`: docks the scene's region at `term.DockSide.Top` (the default) or `term.DockSide.Bottom`.
- [term.remove_lines](#GREYBEL:TERMINAL_REMOVE_LINES)`(count)`: removes the last `count` printed lines.
- [term.replace_line](#GREYBEL:TERMINAL_REPLACE_LINE)`(index, text)`: replaces a printed line counted from the end, 0 being the last.
- [term.scroll_lock](#GREYBEL:TERMINAL_SCROLL_LOCK)`(is_locked)`: 1 locks the scroll position, 0 follows new output.

`term.remove_lines` and `term.replace_line` count lines as printed: a line that Grey Hack wraps into several rows, or a replacement whose text has line breaks, counts as one.

## Input and state

After [greybel.init](#GREYBEL:UTIL_INIT) returned 1, the terminal sends the program a snapshot of its state whenever it changes: keys going down or up, the window's layout, failed commands, transaction results and scene memory. The input functions and `term.state` read the newest snapshot without waiting.

- `poll_input` returns every key press in order, then the latest key still down, as Grey Hack's does.
- [greybel.key_history](#GREYBEL:UTIL_KEY_HISTORY) returns the unread presses, each with its `age`: the milliseconds between the press and the snapshot that carried it. In Grey Hack the snapshot reaches the program up to about 250 ms later, which `age` doesn't include.
- [greybel.active_keys](#GREYBEL:UTIL_ACTIVE_KEYS) returns every key down, in press order, so a player can walk and turn at once; [greybel.is_key_active](#GREYBEL:UTIL_IS_KEY_ACTIVE) checks one. When the window loses focus, no key is down.

```greybel
#import greybel from "greybel:util"
greybel.init
while true
	if greybel.is_key_active("w") then walk
	if greybel.is_key_active("LeftArrow") then turn(-1)
	if greybel.is_key_active("RightArrow") then turn(1)
	wait(0.03)
end while
```

In Grey Hack key changes reach the program late: read taps from `key_history` and active keys from `active_keys`, as [Input and timing](#guide-terminal-extension-input-and-timing) explains. A snapshot stores the presses of the last second, so a program that reads no input for longer misses presses, which `term.state.missed_press_count` counts.

```greyscript
#import greybel from "greybel:util"
#import term from "greybel:terminal"

greybel.init
for frame in range(1, 200)
	key = poll_input
	if key == "Escape" then break
	state = term.state
	if state != null and state.failure_count > 0 then print("Failed: " + state.failures[-1].kind)
	wait(0.05)
end for
```

`user_input` works as usual. Keys pressed while a function waits for the terminal, such as `Transaction.commit`, reach `poll_input` afterwards; Ctrl+C still ends the program.

### Snapshot sections

A snapshot has three sections: `terminal` (the window and text sizes and the dock side), `input` (keys) and `stats` (failed commands, transaction results, truncated updates, missing lines and scene memory). All are on after `greybel.init`. [greybel.disable_snapshot_sections](#GREYBEL:UTIL_DISABLE_SNAPSHOT_SECTIONS) turns off those a program doesn't read, so the terminal sends fewer and smaller snapshots, such as none for each key in a program that reads no keys. [greybel.enable_snapshot_sections](#GREYBEL:UTIL_ENABLE_SNAPSHOT_SECTIONS) turns them on again; presses and failures from meanwhile are skipped. An unknown name stops the program with an error. While a section is off:

- `input`: `poll_input`, `greybel.active_keys`, `greybel.is_key_active` and `greybel.key_history` stop the program with `snapshot section input is disabled`;
- `terminal`: `term.size` and `term.text_size` query the terminal at each call;
- `stats`: the `"transaction"` event doesn't fire; `Transaction.commit` still returns its result;
- `term.state` omits the section's fields.

```greybel
#import greybel from "greybel:util"
#import term from "greybel:terminal"

greybel.init
// A clock that reads no keys.
greybel.disable_snapshot_sections(["input"])
print("Time: 0")
for second in range(1, 10)
	term.replace_line(0, "Time: " + second)
	wait(1)
end for
```

## greybel:scene

A scene is a picture that the terminal draws itself, in a full-width region docked above or below the printed lines: a 2D [Scene](#SCENE), a [Level](#LEVEL) of a 2D map seen in perspective, or a 3D [Space](#SPACE) (sections Levels and Spaces below). A terminal has one scene. The region is as tall as the scene, retaining room for at least one printed line, and `term.dock` selects its side. The terminal stores the scene's objects (sprites of images, shapes, texts and tile maps): create them once, then change only what moves, such as one sprite's `move`, and call [show](#SCENE_SHOW) once per frame to display the current state. Pixels are drawn without smoothing, so they stay sharp.

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"

if not greybel.init then exit("This program needs Greybel's terminal extension.")
scene.palette(["101010", "d03030", "30a0d0", "f0f0f0"])
ball = scene.Image.create(2, 2, scene.encode([1, 2, 2, 1]))
view = scene.Scene.create(0, 0, 160, 100, 2, "101010")
player = view.add_sprite(ball, 10, 40)
floor = view.add_rectangle(0, 96, 160, 4, "f0f0f0")
score = view.add_text("SCORE 0", 2, 2, 8)
for frame in range(1, 150)
	player.move(10 + frame, 40)
	if frame % 30 == 0 then score.set_text("SCORE " + frame)
	view.show
	wait(0.03)
end for
view.destroy
```

- [scene.Scene](#SCENE)`.create(x, y, width, height, scale = 1, background = "000000")`: the terminal's scene at `x`, `y` pixels from the region's top left, `width` × `height` scene pixels (integers, 1 to 1,024 per side), each drawn as `scale` × `scale` screen pixels (1/256 to 16), filled with the opaque `background`. `x`, `y` and `scale` may have fractions. A second scene stops the program with an error until [destroy](#SCENE_DESTROY)`()` removes the first, with its objects. [move](#SCENE_MOVE)`(x, y, width, height, scale)` places and sizes it again.
- Objects, the methods of [Screen](#SCREEN), which a Scene extends: [add_sprite](#SCREEN_ADD_SPRITE)`(image, x, y, source, pivot_x, pivot_y)` shows an image or an area `[sx, sy, sw, sh]` of it, its pivot (below) at `x`, `y`; [add_rectangle](#SCREEN_ADD_RECTANGLE), [add_circle](#SCREEN_ADD_CIRCLE), [add_polygon](#SCREEN_ADD_POLYGON) (3 to 64 points, convex) and [add_line](#SCREEN_ADD_LINE) draw shapes filled with one color and, with an `outline_width`, outlined inside their edge; [add_text](#SCREEN_ADD_TEXT)`(text, x, y, size, color, is_sharp)` writes up to 256 characters in the terminal's font, 4 to 128 pixels high, markup shown as typed and each line break (`char(10)`) starting a line below; [add_tilemap](#SCREEN_ADD_TILEMAP)`(image, tile_width, tile_height, columns, rows, tiles, x, y)` draws a grid of tiles from an atlas image, tile `n` being the `n`th tile of the image row by row and 0 nothing.
- Each object ([SceneObject](#SCENEOBJECT)) has [move](#SCENEOBJECT_MOVE)`(x, y)`, [rotate](#SCENEOBJECT_ROTATE)`(degrees)` (clockwise, around its origin), [scale](#SCENEOBJECT_SCALE)`(scale_x, scale_y)` (1/256 to 64, negative to mirror), [tint](#SCENEOBJECT_TINT)`(color)` (multiplies its colors: `"ffffff80"` fades it to half, `"808080"` darkens it), [set_order](#SCENEOBJECT_SET_ORDER)`(order)` (higher values are drawn over lower ones, equal values by object id), [hide](#SCENEOBJECT_HIDE)`(is_hidden = 1)` and [destroy](#SCENEOBJECT_DESTROY)`()`. [Sprite.set_image](#SPRITE_SET_IMAGE) shows another image area, such as an animation's next frame; [Text.set_text](#TEXT_SET_TEXT) and [Tilemap.set_tiles](#TILEMAP_SET_TILES) replace text and tiles. A method of a destroyed object, or of an object whose scene was destroyed, stops the program with `Runtime error: scene object 3 was destroyed`.
- [Screen.place](#SCREEN_PLACE)`(objects)` moves and turns many objects at once from their `x`, `y` and `rotation` fields, cheaper than a `move` each: set the fields of the objects that changed, then place them.
- [Camera.move](#CAMERA_MOVE)`(x, y, zoom)`: `view.camera` shows scene point `x`, `y` at the scene's center, magnified `zoom` times; it starts at the scene's center at zoom 1, so scene coordinates are pixels from the top left until it moves.
- [scene.palette](#GREYBEL:SCENE_PALETTE)`(colors, first = 0)`: colors as `"rrggbb"` or `"rrggbbaa"` from index `first` on, at most 4,096 in all; alpha `00` is transparent. Images store palette indices, so a new palette recolors every image at the next `show`. A call with `first` replaces only its colors, so cycling the 4 water colors of a 64-color palette sets just those 4; the palette never shrinks. An image may be created before the palette; an index outside the palette draws transparent. Shapes, texts, tints and the background take colors as strings instead.
- [scene.Image](#IMAGE)`.create(width, height, pixels, pivot_x, pivot_y)`: stores palette-indexed pixels in the terminal once, such as a texture, a sprite sheet or a tile atlas, 1 to 1,024 pixels per side, with the fields `id`, `width` and `height`. Pixels are a list of color indices, row by row, or the faster string [scene.encode](#GREYBEL:SCENE_ENCODE) makes of such a list. An image that objects show can't be destroyed or replaced by one of another size. [scene.ImagePack](#IMAGEPACK) contains the images of `build.pack` (section Packed images).
- An image's pivot, `pivot_x`, `pivot_y` of `create` or set by [set_pivot](#IMAGE_SET_PIVOT)`(x, y)`, is the image pixel that sprites and billboards place at their position, also after `set_image`, so animation frames of different sizes stay anchored; a pivot given to `add_sprite` or `add_billboard` wins. Without one a sprite turns around its area's top left and a billboard stands on its area's bottom center.

Positions and sizes are scene pixels and may have fractions; angles are degrees. A scene pixel whose center is inside an object takes its color. Texts are the exception: their edges are smoothed, which washes out small text. A sharp text (`is_sharp` 1) preserves every stroke from 18 scene pixels; smaller sharp texts can lose a thin stroke, such as the upper bar of `=` at 12 pixels, so draw small HUD text from a sprite sheet of glyphs instead.

### Camera layer, screen layer and parallax

A Scene's objects form its camera layer, which [Camera.move](#CAMERA_MOVE) pans and zooms. Its [screen](#SCENE) is a [Screen](#SCREEN) with the same `add_` methods and `place`, whose objects are drawn over the camera layer in scene pixels from the scene's top left, ignoring the camera. [Scene.flash](#SCENE_FLASH)`(color)` blends a color over the camera layer, below the screen layer; `"00000000"` ends it. So a HUD, a pause overlay or a fade to black needs no update when the camera moves.

[set_scroll](#SCENEOBJECT_SET_SCROLL)`(x_factor, y_factor)` makes a camera-layer object move with that share of the camera's movement, for parallax backgrounds: 1, 1 (the default) follows the camera, 0.5, 0.5 moves at half its speed and 0, 0 stays where it is placed; factors are -64 to 64. Zoom still scales every camera-layer object around the view's center. A screen object has no factors: its `set_scroll` stops the program with an error.

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"

if not greybel.init then exit("This program needs Greybel's terminal extension.")
scene.palette(["101828", "304060", "2a6a3a", "f0d040"])
hills = scene.Image.create(64, 16, scene.encode([1] * 1024))
view = scene.Scene.create(0, 0, 160, 100, 2, "101828")
far = view.add_sprite(hills, 0, 60)
far.set_scroll(0.25, 0)
ground = view.add_rectangle(0, 80, 1600, 20, "2a6a3a")
score = view.screen.add_text("SCORE 0", 4, 4, 12, "f0d040", 1)
for frame in range(1, 120)
	view.camera.move(80 + frame * 4, 50)
	if frame % 30 == 0 then score.set_text("SCORE " + frame * 10)
	if frame == 100 then view.flash("00000080")
	view.show
	wait(0.03)
end for
```

### Drawing into images

An image's pixel methods change it inside the terminal, and every sprite that shows it shows the change at the next `show`. A program that draws its own picture, such as a raycaster, draws into an image shown by a sprite as large as the scene:

```greyscript
scene.palette(["000000", "a03020", "3050d0"])
screen = scene.Image.create(320, 200, scene.encode([0] * 64000))
view = scene.Scene.create(0, 0, 320, 200, 2)
view.add_sprite(screen, 0, 0)
screen.fill(0, 0, 320, 100, 2)
screen.columns(wall, columns)
view.show
```

- [frame](#IMAGE_FRAME)`(pixels)` replaces every pixel; [patch](#IMAGE_PATCH)`(x, y, width, height, pixels)` replaces a rectangle; [fill](#IMAGE_FILL)`(x, y, width, height, color)` fills one.
- [blit](#IMAGE_BLIT)`(source, x, y, width, height, sx, sy, sw, sh, shade = 255)`: draws an area of another image scaled into this one, its colors multiplied by `shade` / 255, skipping transparent pixels. Without a size it draws the entire source at its own size.
- [columns](#IMAGE_COLUMNS)`(source, columns)`: draws vertical strips of another image at once, each an [ImageColumn](#IMAGECOLUMN) `[x, top, height, source_x, v, dv, shade]`, such as a raycaster's walls. A strip starts at source row `v` and steps `dv` source rows per strip pixel, both in 1/65,536 source pixels, and rows wrap at the source's height, so a texture repeats down a tall wall. `v = 0` and `dv = floor(source.height * 65536 / height)` stretch the source column over the strip.
- [spans](#IMAGE_SPANS)`(source, spans)`: draws textured horizontal spans at once, such as floors, each an [ImageSpan](#IMAGESPAN) `[y, x1, x2, u, v, du, dv, shade]` with `u`, `v`, `du` and `dv` in 1/65,536 source pixels. It draws pixels `x1` through `x2 - 1`, sampling at `u + du * (x - x1)`, `v + dv * (x - x1)`, wrapped at the source's size. Transparent texels are skipped and `shade` applies as for `blit`.
- [lines](#IMAGE_LINES)`(lines)`: draws palette-colored lines at once, each an [ImageLine](#IMAGELINE) `[x0, y0, x1, y1, color]`, both endpoints included.

`shade` darkens by multiplying, as an object's tint does. A palette color with alpha between `01` and `fe` blends over what is drawn, and a later palette change doesn't recolor those pixels. `fill`, `frame`, `patch` and `lines` draw unshaded.

Pass pixels as a `scene.encode` string and encode each image once, during loading: the first `scene.encode`, or the first image created from a list, takes 30 to 40 ms in Grey Hack once, and later calls are fast. `columns`, `spans` and `lines` replace a GreyScript loop per pixel.

### Levels

A [Level](#LEVEL) is the terminal's scene in 2.5D: a perspective view of walls, floors and ceilings on a 2D map, with billboards that face the camera and backgrounds. `x` and `y` are map coordinates, `y` growing downward as on a map seen from above, `z` is up, all in world units; angles are degrees, clockwise on the map from +x.

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"

if not greybel.init then exit("This program needs Greybel's terminal extension.")
scene.palette(["00000000", "a03020", "c8c0b0", "3a8a3a", "1f5a2a", "3050d0", "90b8e8"])
bricks = scene.Image.create(2, 2, scene.encode([1, 2, 2, 1]))
grass = scene.Image.create(2, 2, scene.encode([3, 4, 4, 3]))
sky = scene.Image.create(4, 2, scene.encode([6, 6, 6, 6, 6, 6, 6, 6]))
crate = scene.Image.create(2, 4, scene.encode([0, 5, 5, 5, 5, 5, 5, 0]))
level = scene.Level.create(0, 0, 160, 100, 2)
level.add_background(sky, 256)
for side in [[0, -64, 256, -64], [256, -64, 256, 64], [256, 64, 0, 64]]
	level.add_wall(side[0], side[1], side[2], side[3], 0, 96, bricks)
end for
level.add_plane([[0, -64], [256, -64], [256, 64], [0, 64]], 0, grass)
crates = [level.add_billboard(crate, 200, -20, 0, 8), level.add_billboard(crate, 160, 30, 0, 8)]
level.fade(512, 32)
for frame in range(1, 120)
	level.camera.move(16 + frame, 0, 41, frame % 60 - 30)
	for billboard in crates
		billboard.x -= 0.5
	end for
	level.place(crates)
	level.show
	wait(0.03)
end for
```

- [scene.Level](#LEVEL)`.create(x, y, width, height, scale = 1, background = "000000")` creates the terminal's scene as [Scene](#SCENE)`.create` does; [move](#WORLD_MOVE), [show](#WORLD_SHOW) and [destroy](#WORLD_DESTROY) work alike. A level takes the objects below and, in its screen layer (section Screen layer below), a Scene's 2D objects; a Scene takes no level objects.
- [LevelCamera.move](#LEVELCAMERA_MOVE)`(x, y, z, angle, field_of_view, pitch, shift)`: `level.camera` puts the eye at map point `x`, `y` at height `z`, facing `angle`, looking `pitch` degrees up (-85 to 85, 0 to start), seeing `field_of_view` degrees (30 to 120, 90 to start) across the level's width; values omitted or `null` stay as they are. `shift` moves the picture, horizon included, that many scene pixels down (negative up, 0 to start) without tilting the camera, so walls stay vertical. It sees from 1 to 131,072 world units ahead.
- [add_wall](#WORLD_ADD_WALL)`(x0, y0, x1, y1, bottom, top, image, u, v, light)`: a vertical quad between two map points, seen from both sides. Its image repeats, one texel per world unit: texel column `u` is at `x0`, `y0` and texel row `v` at the top.
- [add_plane](#WORLD_ADD_PLANE)`(points, z, image, u, v, light)`: a floor or ceiling, a convex polygon of 3 to 64 map points at height `z`, its image repeated along the map's axes with texel `u`, `v` at map point 0, 0.
- [add_billboard](#WORLD_ADD_BILLBOARD)`(image, x, y, z, scale, source, pivot_x, pivot_y, light)`: an image area standing at a point and facing the camera, `scale` world units per texel, its pivot (unless given, its image's pivot, else the area's bottom center) at `x`, `y`, `z`. A [Billboard](#BILLBOARD) has [move](#BILLBOARD_MOVE), [scale](#BILLBOARD_SCALE), [tint](#BILLBOARD_TINT) (`"ffffff80"` makes a ghost) and [set_image](#BILLBOARD_SET_IMAGE); [Level.place](#WORLD_PLACE)`(objects)` moves many billboards and screen objects at once from their `x`, `y`, `z` and `rotation` fields.
- [add_background](#WORLD_ADD_BACKGROUND)`(image, turn_width, top)`: an image behind everything, one texel per scene pixel, repeated across the level's width and panning with the camera's angle, `turn_width` texels per turn. Backgrounds move with the horizon as the camera looks up or down.
- Light: walls, planes and billboards have a light level from 0 (black) to 255 (the image's colors), set when added or by [light](#LITOBJECT_LIGHT)`(level)`. [fade](#WORLD_FADE)`(distance, level)` darkens them with their distance along the camera's direction, down to `level` / 255 of their light at `distance` world units and beyond. [flash](#WORLD_FLASH)`(color)` blends a color over the entire level; `"00000000"` ends it.
- Every object has [hide](#LEVELOBJECT_HIDE) and [destroy](#LEVELOBJECT_DESTROY).

Walls and planes are opaque and hide what is behind them; their images' alpha is ignored. Billboards blend by their alpha, nearer over farther. Then come the flash and the screen layer. A fade splits walls and planes into smaller pieces, which count toward the triangle limit.

A level costs the program little per frame whatever its size: in Grey Hack, moving the camera, placing 20 billboards and showing a level of 200 walls and 40 floors takes about 1.3 ms of script work.

### Spaces

A [Space](#SPACE) is the terminal's scene in 3D: a level's walls, planes, billboards and backgrounds, and meshes, 3D models of triangles that move and turn freely. `scene.Space.create` takes the arguments of `scene.Level.create`, and every method and camera of a level works the same in a space; a level doesn't take meshes.

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"

if not greybel.init then exit("This program needs Greybel's terminal extension.")
scene.palette(["00000000", "c03020", "f0f0f0", "3050d0", "f0d040", "3a8a3a", "1f5a2a"])
crate = scene.Image.create(2, 2, scene.encode([1, 2, 3, 4]))
grass = scene.Image.create(2, 2, scene.encode([5, 6, 6, 5]))
space = scene.Space.create(0, 0, 160, 100, 2)
space.add_plane([[-128, -128], [128, -128], [128, 128], [-128, 128]], 0, grass)
// A cube of 6 faces, each showing the entire 2 × 2 image: [x, y, z, u, v] per corner, 16 units wide.
faces = [[[1, -1, 1], [1, 1, 1], [1, 1, -1], [1, -1, -1]], [[-1, 1, 1], [-1, -1, 1], [-1, -1, -1], [-1, 1, -1]], [[-1, -1, 1], [1, -1, 1], [1, -1, -1], [-1, -1, -1]], [[1, 1, 1], [-1, 1, 1], [-1, 1, -1], [1, 1, -1]], [[-1, -1, 1], [-1, 1, 1], [1, 1, 1], [1, -1, 1]], [[-1, 1, -1], [-1, -1, -1], [1, -1, -1], [1, 1, -1]]]
texels = [[0, 0], [2, 0], [2, 2], [0, 2]]
vertices = []
triangles = []
for face in faces
	start = vertices.len
	for corner in range(0, 3)
		vertices.push([face[corner][0] * 8, face[corner][1] * 8, face[corner][2] * 8, texels[corner][0], texels[corner][1]])
	end for
	triangles.push([start, start + 1, start + 2])
	triangles.push([start, start + 2, start + 3])
end for
box = space.add_mesh(vertices, triangles, crate, 64, 0, 16)
space.camera.move(0, 0, 40, 0, null, -20)
for frame in range(1, 120)
	box.yaw = frame * 3
	box.pitch = frame * 2
	space.place([box])
	space.show
	wait(0.03)
end for
```

- [add_mesh](#SPACE_ADD_MESH)`(vertices, triangles, image, x, y, z, yaw, pitch, roll, scale, light)`: `triangles` (`[a, b, c]`, indices of `vertices` from 0) of 3 to 65,536 `vertices` (`[x, y, z, u, v]`: the mesh's own coordinates in world units and its texel), showing `image` repeated, seen from both sides. Its own coordinates are scaled by `scale`, turned by `roll` around its x axis, then `pitch` (nose up), then `yaw` (clockwise on the map), all in degrees, and moved to map point `x`, `y` at height `z`.
- A [Mesh](#MESH) has [move](#MESH_MOVE)`(x, y, z)`, [turn](#MESH_TURN)`(yaw, pitch, roll)`, [light](#LITOBJECT_LIGHT), [hide](#LEVELOBJECT_HIDE) and [destroy](#LEVELOBJECT_DESTROY); [Space.place](#SPACE_PLACE)`(objects)` moves and turns many billboards, meshes and screen objects at once from their fields `x`, `y`, `z`, `yaw`, `pitch` and `roll` (screen objects `x`, `y` and `rotation`). To change a mesh's triangles, image or scale, destroy it and add another.
- Meshes are drawn and lit as walls and planes are: opaque, darkened by their light and the fade. Each triangle counts toward the triangle limit.

### Screen layer

A level or space has a screen layer like a Scene's `view.screen`: `level.screen`, a [Screen](#SCREEN) with the 2D methods of a Scene (`add_sprite`, `add_rectangle`, `add_circle`, `add_polygon`, `add_line`, `add_text`, `add_tilemap` and `place`). Its objects are drawn over the view after the flash, in scene pixels and in their order, without the camera: x 0, y 0 is the level's top left. A status bar, an equipped item, messages or a map need no projection math, and the flash doesn't tint them.

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"

if not greybel.init then exit("This program needs Greybel's terminal extension.")
scene.palette(["00000000", "a03020", "c8c0b0", "404040", "f0d040"])
bricks = scene.Image.create(2, 2, scene.encode([1, 2, 2, 1]))
marker = scene.Image.create(4, 6, scene.encode([0, 3, 3, 0] * 6), 2, 6)
level = scene.Level.create(0, 0, 160, 100, 2)
level.add_wall(128, -64, 128, 64, 0, 96, bricks)
bar = level.screen.add_rectangle(0, 88, 160, 12, "404040")
health = level.screen.add_text("100%", 4, 90, 8, "f0d040")
hud = level.screen.add_sprite(marker, 80, 88)
hud.set_order(1)
for frame in range(1, 60)
	level.camera.move(frame, 0, 41, 0)
	hud.y = 88 + frame % 4
	level.place([hud])
	if frame % 20 == 0 then health.set_text((100 - frame) + "%")
	level.show
	wait(0.03)
end for
```

Screen objects count toward the object and triangle limits as a Scene's do. `move`, `rotate` and `set_order` take only 2D objects; `scale` and `tint` take billboards and 2D objects. `level.destroy` destroys the screen and its objects too.

## Transactions and uploads

Grey Hack can lose a large upload's output without an error. Put commands that belong together, such as a level's palette and textures, in a [greybel.Transaction](#TRANSACTION): the terminal runs them in one frame only when all of them arrived, and `commit` reports whether they did. Check it for every upload that matters, and retry:

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"

level = {"palette": ["000000", "ffffff"], "pictures": [[2, 2, scene.encode([0, 1, 1, 0])]]}
if not greybel.init then exit("This program needs Greybel's terminal extension.")
transaction = greybel.Transaction.create
for attempt in range(1, 3)
	transaction.begin
	scene.palette(level.palette)
	textures = []
	for picture in level.pictures
		textures.push(scene.Image.create(picture[0], picture[1], picture[2]))
	end for
	result = transaction.commit
	if result.is_applied then break
end for
if not result.is_applied then exit("Level upload failed: " + result.reason)
```

The scene and image calls between `begin` and `commit` belong to the transaction: `scene.palette`, every `Image` method, `Scene.create` and every scene, camera and object method. `greybel:terminal` functions run at once, so a progress line with `term.replace_line` updates while the images wait for the commit. `commit` returns within a frame with a [CommitResult](#COMMITRESULT):

- `is_applied`: 1 when every command arrived and ran.
- `reason`: empty when applied; else `incomplete: <arrival_count> of <command_count> commands arrived`, `the transaction's commands would use more than 67108864 bytes`, `no Commit within 30 s`, `the terminal sent <message>` when it rejected the transaction, or `the terminal extension is unavailable`, so a fallback renderer can branch on it.
- `arrival_count` and `command_count`: the commands the terminal received and the commands the transaction counted.
- `failures`: the commands that failed while running, such as a sprite of a missing image, as [CommandFailure](#COMMANDFAILURE) maps with the command's `kind`; the terminal prints each failure as a line. They don't undo the others.

A transaction never retries by itself: call `begin`, make its calls again and call `commit`. Only one transaction can be open: a second `begin` before `commit`, or `commit` without `begin`, stops the program with an error. The terminal drops a transaction when 30 seconds pass without its `commit` or when the program ends.

### Packed images

`build.pack` in `greybel.json` turns PNG files into compressed upload files, which load faster than images created in GreyScript and don't count against a script's size:

```json
{
  "build": {
    "pack": [{ "files": ["art/walls/*.png"], "palette": "art/palette.txt", "output": "walls.pak", "module": "src/art/walls.src" }]
  }
}
```

The `palette` file lists the colors as `RRGGBB` or `RRGGBBAA`; every PNG pixel must be one of them, a fully transparent pixel taking its color with alpha `00`. `output` names the upload files, which go next to the [assets](#guide-tools-configuration): `walls.pak`, `walls.2.pak` and so on, at most 160,000 characters each. `level` (0 to 9, default 6) sets the compression. Images have at most 1,024 pixels per side. A PNG's `grAb` chunk, which sprite editors such as SLADE write, gives its image that pivot.

Each build and run writes the entry's `module`, which a program imports: it exports `PALETTE` for [scene.palette](#GREYBEL:SCENE_PALETTE), `PACK`, a [scene.ImagePack](#IMAGEPACK) of the images, and `IMAGES`, each PNG path's image, so a program uses them like images it created and never handles their ids:

```greyscript
// Generated by greybel pack from build.pack "walls.pak"; edit greybel.json instead.
#import scene from "greybel:scene"

export const FILES = [
	#envar ASSET_FOLDER + "walls.pak",
	#envar ASSET_FOLDER + "walls.2.pak",
]
export const PALETTE = ["000000", "8a3324", "c9a66b", "00000000"]
export const PACK = scene.ImagePack.create(FILES, [
	[64, 64],
	[64, 128],
])
export const IMAGES = {
	"art/walls/brick.png": PACK.images[0],
	"art/walls/wood.png": PACK.images[1],
}
```

[greybel.upload](#GREYBEL:UTIL_UPLOAD) sends a module's images into the open transaction and returns null, or else as a transaction of its own and returns its result. A missing upload file returns a result whose reason names it, before anything is sent:

```greyscript
#import greybel from "greybel:util"
#import scene from "greybel:scene"
#import term from "greybel:terminal"
#import walls from "art/walls.src"

show_progress = function(event)
	term.replace_line(0, "Loading " + event.name + ": " + floor(event.progress * 100 / event.total) + "%")
end function

greybel.init
print("Loading")
scene.palette(walls.PALETTE)
greybel.on("upload", @show_progress)
result = greybel.upload(walls)
greybel.off("upload", @show_progress)
if not result.is_applied then exit("Upload failed: " + result.reason)
view = scene.Scene.create(0, 0, 320, 200)
view.add_sprite(walls.IMAGES["art/walls/brick.png"], 0, 0)
view.show
```

### Events

[greybel.on](#GREYBEL:UTIL_ON) calls a callback with one map per event, in the order they happen, until [greybel.off](#GREYBEL:UTIL_OFF) removes it.

- `"upload"`: as `greybel.upload` sends its files, with `name` (the first upload file's name), `part` and `part_count` (the file and the file count), and `progress` and `total` (characters), for a progress line.
- `"transaction"`: when a transaction's result arrives, with `transaction`, `is_applied`, `arrival_count`, `command_count` and `failures`, while the `stats` snapshot section is on.
- `"wait"`: when the library pauses briefly so a large output isn't cut (see Limits), with `characters` (sent since the previous pause) and `seconds`.

## Limits

- **Memory:** the images and the scene of one terminal share 67,108,864 bytes. An image uses about 5 bytes per pixel (a few more once drawn with shades, translucent colors or palette indices of 256 and up), the scene 4 per scene pixel, a tile map 2 per tile, and a mesh 20 per vertex and 12 per triangle. A command past the budget fails with `terminal extension: images and the scene would use more than 67108864 bytes`; `Image.destroy` frees an image, and `term.state.memory` reports the use.
- **Objects and triangles:** a scene has at most 4,096 objects, screen objects included, and 20,000 triangles: a rectangle, a line, a billboard and a background 2, a circle 30, a polygon of n points n - 2, an outline 2 per side, a wall 2 per piece of its fade, a plane the triangles of its polygon and fade, and a mesh its triangles. A `fade` that would pass the limit fails.
- **Sizes:** scenes and images have 1 to 1,024 pixels per side, a scene's counted before its `scale`. A maximized window, such as 1,793 × 993 pixels, is larger, so a scene that fills it uses a `scale` above 1, such as 448 × 232 at `scale` 4. Positions and texel offsets range from -65,536 to 65,536; sizes, radii, widths and fade distances from 0 to 65,536.
- **Output:** commands count toward Grey Hack's 160,000 characters per terminal update like printed text (see the GreyScript chapter's `Terminal output` section). After `greybel.init` the library splits large output, such as uploads and many drawing commands, and pauses briefly between the parts. A single print or image over the limit can still be cut: limit an `Image.create` or `frame` to about 140,000 pixels, such as 370 × 370, or split the picture or pack it with `build.pack`.
- **Missing lines:** Grey Hack's `clear_screen` discards the output it hasn't sent yet. The library's `clear_screen` waits for its command lines first, but a command line printed with `@print` right before the built-in `clear_screen` never arrives. The library numbers the command lines it prints, so the terminal counts each number it never received in `term.state.missing_line_count`, which isn't a failed command; it still runs the lines that arrive.

A command over a limit fails with its failure line and changes nothing. The simulator and the message hook enforce the same limits, and Greybel MCP's `performance` reports the memory use and warns about terminal updates over the limit.

## greybel:admin

`#import admin from "greybel:admin"` gives the `admin` object that sets up and inspects the simulated world: the clock and date, networks and their computers, economy state and actions the game has only in its interface (see "Simulated world administration" in the Tools chapter and the [admin](#ADMIN), [adminNetwork](#ADMINNETWORK) and [adminComputer](#ADMINCOMPUTER) types on [greybel:admin](#GREYBEL:ADMIN)'s page in the Greybel libraries tab). It is `null` when the host turns administration off. Only the simulator has this module: a build, its installer and a run in the game refuse a program that imports it.

```
#import admin from "greybel:admin"

print admin.networks
admin.tick(60)
```
