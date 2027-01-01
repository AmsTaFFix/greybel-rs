use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Database, Dialect, Workspace};

use super::{globals_in, uri};

pub fn load(dialect: Dialect, files: &[(&str, &str)]) -> Workspace<Database> {
    let provider: MemoryProvider = files.iter().copied().collect();

    super::workspace::load(dialect, &provider, &["/main.src"])
}

pub fn with_shared_include() -> Workspace<Database> {
    load(
        Dialect::Greybel,
        &[
            (
                "/main.src",
                "#include \"lib.src\"\nout = helper\ncount = shared",
            ),
            (
                "/lib.src",
                "helper = function\n  return \"x\"\nend function\nshared = 1",
            ),
        ],
    )
}

pub fn with_module_import() -> Workspace<Database> {
    load(
        Dialect::Greybel,
        &[
            (
                "/main.src",
                "#import lib from \"lib.src\"\nname = lib.name\nresult = lib.run\nprint secret",
            ),
            (
                "/lib.src",
                "secret = 1\nrun = function\n  return secret\nend function\nmodule.exports = {\"name\": \"lib\", \"run\": @run}",
            ),
        ],
    )
}

pub fn with_exported_module() -> Workspace<Database> {
    load(
        Dialect::Greybel,
        &[
            (
                "/main.src",
                "#import game from \"game.src\"\nupdate = function\n  game.shoot(1)\nend function\ngame.shoot(2)",
            ),
            (
                "/game.src",
                "export shoot = function(x)\n  return x\nend function\nexport handle_input = function\n  shoot(3)\nend function",
            ),
        ],
    )
}

pub fn with_module_exports_map() -> Workspace<Database> {
    load(
        Dialect::Greybel,
        &[
            (
                "/main.src",
                "#import game from \"game.src\"\nupdate = function\n  game.shoot(1)\nend function\ngame.shoot(2)",
            ),
            (
                "/game.src",
                "shoot = function(x)\n  return x\nend function\nhandle_input = function\n  shoot(3)\nend function\nmodule.exports = {\"shoot\": @shoot}",
            ),
        ],
    )
}

pub fn with_shared_library() -> Workspace<Database> {
    let provider: MemoryProvider = [
        (
            "/main.src",
            "#import lib from \"lib.src\"\nrun = function\n  lib.format(1)\nend function",
        ),
        ("/tool.src", "#import lib from \"lib.src\"\nlib.format(2)"),
        (
            "/lib.src",
            "export format = function(x)\n  return x\nend function",
        ),
    ]
    .into_iter()
    .collect();

    super::workspace::load(Dialect::Greybel, &provider, &["/main.src", "/tool.src"])
}

pub fn with_shared_members() -> Workspace<Database> {
    let provider: MemoryProvider = [
        (
            "/main.src",
            "#import App from \"app.src\"\nrun = function\n  App.reset\n  App.format(1)\n  return App.format\nend function",
        ),
        (
            "/tool.src",
            "#import App from \"app.src\"\nApp.reset\nhandler = @App.format",
        ),
        (
            "/app.src",
            "App = {}\nApp.format = function(x = 1)\n  return x\nend function\nApp.reset = function\n  App.state = null\nend function\nmodule.exports = App",
        ),
    ]
    .into_iter()
    .collect();

    super::workspace::load(Dialect::Greybel, &provider, &["/main.src", "/tool.src"])
}

pub fn with_dependency() -> Workspace<Database> {
    load(
        Dialect::Greybel,
        &[
            ("/main.src", "#include \"lib.src\"\nout = value"),
            ("/lib.src", "value = 1"),
        ],
    )
}

pub fn with_edited_dependency() -> Workspace<Database> {
    let mut workspace = with_dependency();

    globals_in(&workspace, "/main.src", &["out"]);
    workspace.set_file(&uri("/lib.src"), "value = \"changed\"");

    workspace
}

pub fn with_edited_dependent() -> Workspace<Database> {
    let mut workspace = with_edited_dependency();

    globals_in(&workspace, "/main.src", &["out"]);
    workspace.set_file(&uri("/main.src"), "#include \"lib.src\"\nout = [value]");

    workspace
}

pub fn with_missing_imports() -> Workspace<Database> {
    load(
        Dialect::Greybel,
        &[(
            "/main.src",
            "#import HelloWord from \"library/hello-world.src\";\n#import HelloName from \"library/hello-name.src\";\nHelloWord\nHelloName(\"Joe\")",
        )],
    )
}
