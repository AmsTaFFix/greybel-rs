use std::path::{Path, PathBuf};

use greybel_documents::Uri;

pub const MAIN: &str = r#"import_code("lib.src")
greet = function(name)
	return App.utils.format("hi " + name)
end function
first = function()
	x = 1
	return x
end function
second = function()
	x = 2
	return x
end function
print greet("ada")
"#;

pub const LIB: &str = r#"App = {}
App.utils = {}
// Wraps a value in brackets.
// @param {string} value - what to wrap
// @return {string}
App.utils.format = function(value)
	return "[" + value + "]"
end function
"#;

pub fn create_project(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-code-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(&folder).expect("creates the folder");
    std::fs::write(folder.join("main.src"), MAIN).expect("writes");
    std::fs::write(folder.join("lib.src"), LIB).expect("writes");
    std::fs::write(folder.join("greybel.json"), "{}").expect("writes");

    folder
}

pub fn format_path(folder: &Path, file: &str) -> String {
    Uri::file(&folder.join(file).to_string_lossy()).label()
}

pub const SPRITE_MOTION_CODE: &str = r#"#import greybel from "greybel:util"
#import scene from "greybel:scene"
greybel.init
scene.palette(["000000", "d03030"])
square = scene.Image.create(4, 4, [1] * 16)
view = scene.Scene.create(0, 0, 100, 50, 4, "000000")
sprite = view.add_sprite(square, 0, 20)
for n in range(1, 40)
	sprite.move(n * 2, 20)
	view.show
	wait(0.05)
end for"#;

pub const MODULE_ENTRY: &str = "#import lib from \"lib.src\"\nlib.create\n";

pub const MODULE_LIBRARY: &str = "label = \"module\"\ncreate = function\n  progress = function\n    print label\n  end function\n  progress\nend function\nmodule.exports = { \"create\": @create }\n";

pub fn create_project_from_files(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("greybel-mcp-project-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    for (path, text) in files {
        let file = folder.join(path);

        std::fs::create_dir_all(file.parent().expect("a folder")).expect("creates the folder");
        std::fs::write(file, text).expect("writes");
    }

    folder
}

const NESTED_MANIFEST: &str = r#"{ "entries": ["src/main.src"], "extensions": ["src"] }"#;

pub const NESTED_PROJECT_FILES: [(&str, &str); 6] = [
    ("greybel.json", NESTED_MANIFEST),
    ("src/lib/table.src", "TABLE = {\"name\": \"outer\"}\n"),
    (
        "src/main.src",
        "import_code(\"/src/lib/table.src\")\nprint(\"outer: \" + TABLE.name)\n",
    ),
    ("tools/other/greybel.json", NESTED_MANIFEST),
    (
        "tools/other/src/lib/table.src",
        "TABLE = {\"name\": \"other\"}\n",
    ),
    (
        "tools/other/src/main.src",
        "import_code(\"/src/lib/table.src\")\nprint(\"other: \" + TABLE.name)\n",
    ),
];

pub const OVERRIDE_MAIN: &str = r#"class Animal
	constructor(name)
		self.name = name
	end function

	sound()
		return "..."
	end function

	announce()
		return self.name + " says " + self.sound
	end function
end class

class Dog extends Animal
	sound()
		return "woof"
	end function
end class

print Dog.create("Rex").announce
print Animal.create("Thing").announce
"#;

pub const NESTED_BASE_CLASS_FILES: [(&str, &str); 4] = [
    ("greybel.json", NESTED_MANIFEST),
    (
        "src/main.src",
        "import_code(\"/tools/other/src/lib/animal.src\")\nDog = new Animal\nDog.sound = function\n  return \"woof\"\nend function\nprint(Dog.announce)\n",
    ),
    ("tools/other/greybel.json", NESTED_MANIFEST),
    (
        "tools/other/src/lib/animal.src",
        "Animal = {}\nAnimal.sound = function\n  return \"...\"\nend function\nAnimal.announce = function\n  return self.sound\nend function\n",
    ),
];

pub const SHARED_CALL_MAIN: &str = r#"class Cat
	constructor(name)
		self.name = name
	end function

	describe()
		return self.name + " mews"
	end function
end class

class Robot
	constructor(id)
		self.id = id
	end function

	describe()
		return "unit " + self.id + " beeps"
	end function
end class

talk = function(thing)
	return thing.describe
end function

print talk(Cat.create("Tom"))
print talk(Robot.create(7))
"#;

pub const NESTED_SHARED_CALL_FILES: [(&str, &str); 4] = [
    ("greybel.json", NESTED_MANIFEST),
    (
        "src/main.src",
        "import_code(\"/tools/other/src/lib/robot.src\")\nCat = {}\nCat.describe = function\n  return \"mew\"\nend function\ntalk = function(thing)\n  return thing.describe\nend function\nprint(talk(Cat))\nprint(talk(Robot))\n",
    ),
    ("tools/other/greybel.json", NESTED_MANIFEST),
    (
        "tools/other/src/lib/robot.src",
        "Robot = {}\nRobot.describe = function\n  return \"beep\"\nend function\n",
    ),
];

pub const BUILTIN_CALL_MAIN: &str = "class Stack\n  constructor\n    self.items = []\n  end function\n  push(value)\n    self.items.push(value)\n  end function\nend class\nadd = function(target, value)\n  target.push(value)\nend function\nadd(Stack.create, 1)\nadd([], 2)\n";

pub const UNREACHABLE_MAIN: &str = r#"class Character
	constructor(name)
		self.name = name
		self.gear = {"weapon": "sword"}
		return self
	end function

	equipped(kind)
		return self.gear[kind]
	end function
end class

describe = function(who)
	return who.name + " holds a " + who.equipped("weapon")
end function

print describe(Character.create("Ada"))
"#;

pub const UNREACHABLE_POTION: &str = r#"export coat = function(owner)
	weapon = owner.equipped("weapon")
	return "You coat the " + weapon + "."
end function

export weapon = function(holder)
	return holder.equipped("weapon")
end function
"#;

pub const UNREACHABLE_HELPERS: &str = r#"weapon = function(holder)
	return holder.equipped("weapon")
end function
"#;

pub const MAIN_WITH_IMPORT: &str = r#"#import potion from "potion.src"
class Character
	constructor(name)
		self.name = name
		self.gear = {"weapon": "sword"}
		return self
	end function

	equipped(kind)
		return self.gear[kind]
	end function
end class

describe = function(who)
	return who.name + " holds a " + who.equipped("weapon")
end function

print describe(Character.create("Ada"))
print potion.weapon(Character.create("Bo"))
"#;

pub fn create_png(color: [u8; 3]) -> Vec<u8> {
    create_row_png(&[color])
}

pub fn create_row_png(colors: &[[u8; 3]]) -> Vec<u8> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut png,
        u32::try_from(colors.len()).expect("a small image"),
        1,
    );

    encoder.set_color(png::ColorType::Rgb);

    let mut writer = encoder.write_header().expect("a PNG header");

    writer
        .write_image_data(colors.as_flattened())
        .expect("the PNG pixels");
    writer.finish().expect("a PNG");

    png
}

pub fn create_pack_project(name: &str) -> PathBuf {
    let folder = create_project_from_files(
        name,
        &[
            (
                "greybel.json",
                r#"{"entries": ["main.src"], "build": {"assets": {"files": ["data/*.txt"], "ingameFolder": "/home/pack"}, "pack": [{"files": ["art/*.png"], "palette": "palette.txt", "output": "art.pak", "module": "art.src"}]}}"#,
            ),
            (
                "main.src",
                "#import art from \"art.src\"\nfor path in art.IMAGES.indexes.sort\n\tprint(path + \" \" + art.IMAGES[path].id)\nend for",
            ),
            (
                "art.src",
                "// Generated by greybel pack from build.pack \"art.pak\"; edit greybel.json instead.\nexport const FILES = []\nexport const IMAGES = {}\n",
            ),
            ("palette.txt", "0000ff ff0000"),
            ("data/a.txt", "a"),
        ],
    );

    std::fs::create_dir_all(folder.join("art")).expect("creates the folder");
    std::fs::write(folder.join("art/a.png"), create_png([255, 0, 0])).expect("writes");

    folder
}

/// An `ImageOffset` moves the pack's `Image` commands past the image the program creates.
pub fn create_sprite_pack_project(name: &str) -> PathBuf {
    let folder = create_project_from_files(
        name,
        &[
            (
                "greybel.json",
                r#"{"entries": ["main.src"], "build": {"pack": [{"files": ["art/*.png"], "palette": "palette.txt", "output": "art.pak", "module": "art.src"}]}, "run": {"user": "Root"}}"#,
            ),
            (
                "main.src",
                r#"#import greybel from "greybel:util"
#import terminal from "greybel:terminal"
#import scene from "greybel:scene"
greybel.init
scene.palette(["ff0000", "0000ff"])
scene.Image.create(1, 1, [0])
#import art from "art.src"
greybel.upload(art)
view = scene.Scene.create(0, 0, 32, 16, 1, "203060")
wide = art.IMAGES["art/b.png"]
sprite = view.add_sprite(wide, 0, 0, [0, 0, wide.width, wide.height], 0, 0)
view.show
for i in range(1, 3)
	sprite.x = i
	view.place([sprite])
	view.show
	wait(0.05)
end for
print("failures: " + terminal.state.failure_count)"#,
            ),
            (
                "art.src",
                "// Generated by greybel pack from build.pack \"art.pak\"; edit greybel.json instead.\nexport const FILES = []\nexport const IMAGES = {}\n",
            ),
            ("palette.txt", "ff0000 0000ff"),
        ],
    );

    std::fs::create_dir_all(folder.join("art")).expect("creates the folder");
    std::fs::write(folder.join("art/a.png"), create_png([255, 0, 0])).expect("writes");
    std::fs::write(
        folder.join("art/b.png"),
        create_row_png(&[[0, 0, 255], [255, 0, 0]]),
    )
    .expect("writes");

    folder
}

pub const SAVE_SLOTS: &str = "export SaveSlots = {}
SaveSlots.create = function(folder)
  slots = new SaveSlots
  slots.folder = folder
  return slots
end function
SaveSlots.delete = function(slot)
  return \"deleted \" + slot
end function
";

pub const LAUNCHER: &str = "#import save_slots from \"save_slots.src\"
export Launcher = {}
Launcher.create = function(slots)
  launcher = new Launcher
  launcher.slots = slots
  return launcher
end function
Launcher.delete_slot = function(slot)
  return self.slots.delete(slot)
end function
";

pub const MEMBER_MAIN: &str = "#import save_slots from \"save_slots.src\"
#import launcher from \"launcher.src\"
slots = save_slots.SaveSlots.create(\"saves\")
window = launcher.Launcher.create(slots)
print window.delete_slot(1)
clear = function(target)
  return target.delete(3)
end function
";

pub const MENU: &str = "export Menu = {}
Menu.create = function()
  return new Menu
end function
Menu.move = function(action)
  return action
end function
Menu.send = function(message)
  return message
end function
Menu.remove = function(index)
  return index
end function
";

pub const GAME: &str = "#import term from \"greybel:terminal\"
export tick = function(enemy, intent, menu)
  enemy.move = 1
  if enemy.move < 1 then enemy.move = enemy.move + 0.5
  if intent.move == \"back\" then return 0
  menu.move(1)
  inventory = [1, 2]
  inventory.remove(0)
  enemy.items.remove(0)
  return menu.send(2)
end function
";

pub const MENU_MAIN: &str = "#import menus from \"menu.src\"
#import game from \"game.src\"
menu = menus.Menu.create
menu.move(1)
";

pub fn create_menu_project(name: &str) -> PathBuf {
    create_project_from_files(
        name,
        &[
            ("greybel.json", r#"{ "entries": ["src/main.src"] }"#),
            ("src/menu.src", MENU),
            ("src/game.src", GAME),
            ("src/main.src", MENU_MAIN),
        ],
    )
}
