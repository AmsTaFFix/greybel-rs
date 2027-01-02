use crate::support::move_member::{BELL, GONG, GONG_SOURCE, MoveProject};

fn move_ring(body: &str, gong: &str, main: &str) -> MoveProject {
    let bell = format!("Bell = {{}}\n\n{body}\nmodule.exports = Bell\n");

    MoveProject::new(&[(BELL, &bell), (GONG, gong), ("/main.src", main)])
}

#[test]
fn should_move_a_member_with_its_comment_and_rename_its_uses() {
    let project = MoveProject::new(&[
        (
            BELL,
            "// About bells.\nBell = {}\n\n// @param {number} n\n// @returns {number}\nBell.|ring = function(n)\n    if n == 0 then return 0\n    return Bell.ring(n - 1)\nend function\n\n// @returns {number}\nBell.stop = function()\n    return 1\nend function\n\nmodule.exports = Bell\n",
        ),
        (GONG, GONG_SOURCE),
        (
            "/main.src",
            "#import Bell from \"lib/bell.src\"\n\nprint Bell.ring(1)\nfor i in [1]\n    once = @Bell.ring\n    Bell[\"ring\"](2)\n    print Bell.stop\nend for\n",
        ),
        (
            "/other.src",
            "#import Bell from \"lib/bell.src\"\nprint Bell.ring(1)\n",
        ),
        (
            "/quiet.src",
            "#import Bell from \"lib/bell.src\"\nprint Bell.stop\n",
        ),
    ]);
    let moved = project.moved();

    assert_eq!(
        moved.keys().copied().collect::<Vec<_>>(),
        [BELL, "/main.src", "/other.src", GONG]
    );
    assert_eq!(
        moved[BELL],
        "// About bells.\nBell = {}\n\n// @returns {number}\nBell.stop = function()\n    return 1\nend function\n\nmodule.exports = Bell\n"
    );
    assert_eq!(
        moved[GONG],
        "Gong = {}\n\n// @param {number} n\n// @returns {number}\nGong.ring = function(n)\n    if n == 0 then return 0\n    return Gong.ring(n - 1)\nend function\n\nmodule.exports = Gong\n"
    );
    assert_eq!(
        moved["/main.src"],
        "#import Bell from \"lib/bell.src\"\n#import Gong from \"sound/gong.src\"\n\nprint Gong.ring(1)\nfor i in [1]\n    once = @Gong.ring\n    Gong[\"ring\"](2)\n    print Bell.stop\nend for\n"
    );
    assert_eq!(
        moved["/other.src"],
        "#import Gong from \"sound/gong.src\"\nprint Gong.ring(1)\n"
    );
}

#[test]
fn should_move_the_member_from_a_position_on_a_use() {
    let project = MoveProject::new(&[
        (BELL, "Bell = {}\nBell.ring = 1\nmodule.exports = Bell\n"),
        (GONG, GONG_SOURCE),
        (
            "/main.src",
            "#import Bell from \"lib/bell.src\"\nprint Bell.|ring\n",
        ),
    ]);

    assert_eq!(
        project.moved()["/main.src"],
        "#import Gong from \"sound/gong.src\"\nprint Gong.ring\n"
    );
}

#[test]
fn should_move_a_plain_value_from_between_other_lines() {
    let project = move_ring(
        "Bell.low = 1\nBell.|ring = [1, 2] // notes\nBell.high = 3\n",
        "Gong = {}\nGong.size = 1\nmodule.exports = Gong\n",
        "#import Bell from \"lib/bell.src\"\nBell.ring = [3]\nprint Bell.low\n",
    );
    let moved = project.moved();

    assert_eq!(
        moved[BELL],
        "Bell = {}\n\nBell.low = 1\nBell.high = 3\n\nmodule.exports = Bell\n"
    );
    assert_eq!(
        moved[GONG],
        "Gong = {}\nGong.size = 1\n\nGong.ring = [1, 2] // notes\n\nmodule.exports = Gong\n"
    );
    assert_eq!(
        moved["/main.src"],
        "#import Bell from \"lib/bell.src\"\n#import Gong from \"sound/gong.src\"\nGong.ring = [3]\nprint Bell.low\n"
    );
}

#[test]
fn should_move_the_imports_that_the_member_needs() {
    let project = MoveProject::new(&[
        (
            BELL,
            "// Game script.\n#import Metal from \"./metal.src\"\n#import Shape from \"./shape.src\"\n#import Size from \"./size.src\"\n\nBell = {}\n\n// @param {Shape} shape\nBell.|ring = function(shape)\n    return Metal.iron + Size.big + Bell.stop + Gong.size\nend function\n\nBell.stop = Size.big\n\nmodule.exports = Bell\n"
                .replace("#import Size", "#import Gong from \"../sound/gong.src\"\n#import Size")
                .as_str(),
        ),
        ("/lib/metal.src", "Metal = {\"iron\": 1}\nmodule.exports = Metal\n"),
        (
            "/lib/shape.src",
            "// @type Shape\n// @property {number} edges\nShape = {\"edges\": 1}\nmodule.exports = Shape\n",
        ),
        ("/lib/size.src", "Size = {\"big\": 1}\nmodule.exports = Size\n"),
        (
            GONG,
            "// Game script.\n\nGong = {}\nGong.size = 1\n\nmodule.exports = Gong\n",
        ),
    ]);
    let moved = project.moved();

    assert_eq!(
        moved[BELL],
        "// Game script.\n#import Size from \"./size.src\"\n\nBell = {}\n\nBell.stop = Size.big\n\nmodule.exports = Bell\n"
    );
    assert_eq!(
        moved[GONG],
        "// Game script.\n#import Metal from \"../lib/metal.src\"\n#import Size from \"../lib/size.src\"\n#import Bell from \"../lib/bell.src\"\n#import Shape from \"../lib/shape.src\"\n\nGong = {}\nGong.size = 1\n\n// @param {Shape} shape\nGong.ring = function(shape)\n    return Metal.iron + Size.big + Bell.stop + Gong.size\nend function\n\nmodule.exports = Gong\n"
    );
}

#[test]
fn should_keep_an_import_that_only_an_annotation_uses() {
    let project = MoveProject::new(&[
        (
            BELL,
            "// @type Clapper\n// @property {number} weight\n\nBell = {}\nBell.|ring = 1\nmodule.exports = Bell\n",
        ),
        (GONG, GONG_SOURCE),
        (
            "/main.src",
            "#import Bell from \"lib/bell.src\"\n// @param {Clapper} c\nf = function(c)\n    return Bell.ring\nend function\n",
        ),
    ]);

    assert_eq!(
        project.moved()["/main.src"],
        "#import Bell from \"lib/bell.src\"\n#import Gong from \"sound/gong.src\"\n// @param {Clapper} c\nf = function(c)\n    return Gong.ring\nend function\n"
    );
}

#[test]
fn should_import_the_source_for_a_type_that_it_declares() {
    let project = MoveProject::new(&[
        (
            BELL,
            "// @type Clapper\n// @property {number} weight\n\nBell = {}\n\n// @param {Clapper} c\nBell.|ring = function(c)\n    return 1\nend function\n\nmodule.exports = Bell\n",
        ),
        (GONG, GONG_SOURCE),
    ]);

    assert!(
        project.moved()[GONG].starts_with("#import Bell from \"../lib/bell.src\"\nGong = {}\n")
    );
}

#[test]
fn should_give_the_source_the_import_of_the_target() {
    let project = move_ring(
        "Bell.|ring = function()\n    return 1\nend function\n\nBell.twice = function()\n    return Bell.ring * 2\nend function\n",
        GONG_SOURCE,
        "print 1\n",
    );

    assert_eq!(
        project.moved()[BELL],
        "#import Gong from \"../sound/gong.src\"\nBell = {}\n\nBell.twice = function()\n    return Gong.ring * 2\nend function\n\nmodule.exports = Bell\n"
    );
}

#[test]
fn should_drop_the_import_of_the_source_from_the_target() {
    let project = move_ring(
        "Bell.|ring = function()\n    return 1\nend function\n",
        "#import Bell from \"../lib/bell.src\"\nGong = {}\n\nGong.strike = function()\n    return Bell.ring\nend function\n\nmodule.exports = Gong\n",
        "print 1\n",
    );

    assert_eq!(
        project.moved()[GONG],
        "Gong = {}\n\nGong.strike = function()\n    return Gong.ring\nend function\n\nGong.ring = function()\n    return 1\nend function\n\nmodule.exports = Gong\n"
    );
}

#[test]
fn should_keep_the_line_endings_of_the_target() {
    let project = move_ring(
        "Bell.|ring = function()\n    return 1\nend function\n",
        &GONG_SOURCE.replace('\n', "\r\n"),
        "print 1\n",
    );

    assert_eq!(
        project.moved()[GONG],
        "Gong = {}\r\n\r\nGong.ring = function()\r\n    return 1\r\nend function\r\n\r\nmodule.exports = Gong\r\n"
    );
}

#[test]
fn should_refuse_a_name_that_the_target_has() {
    let in_map = move_ring(
        "Bell.|ring = 1\n",
        "Gong = {\"ring\": 2}\nmodule.exports = Gong\n",
        "print 1\n",
    );
    let from_outside = move_ring(
        "Bell.|ring = 1\n",
        GONG_SOURCE,
        "#import Gong from \"sound/gong.src\"\nGong.ring = 2\n",
    );

    assert_eq!(
        in_map.refusal(),
        "Can't move: /sound/gong.src:1: `Gong` already has `ring`."
    );
    assert_eq!(
        from_outside.refusal(),
        "Can't move: /main.src:2: `Gong` already has `ring`."
    );
}

#[test]
fn should_refuse_uses_on_values_of_unknown_type() {
    let project = move_ring(
        "Bell.|ring = function()\n    return 1\nend function\n",
        GONG_SOURCE,
        "#import Bell from \"lib/bell.src\"\nf = function(x)\n    return x.ring\nend function\nprint Bell.ring\n",
    );

    assert_eq!(
        project.refusal(),
        "Can't move: /main.src:3: this `ring` belongs to a value of unknown type."
    );
}

#[test]
fn should_refuse_a_member_whose_name_a_call_uses_as_a_key_of_its_module() {
    let move_with = |body: &str| {
        move_ring(
            "Bell.|ring = 1\n",
            GONG_SOURCE,
            &format!(
                "#import Bell from \"lib/bell.src\"\nread = function(owner, name)\n    {body}\nend function\nread(Bell, \"ring\")\n"
            ),
        )
    };

    assert_eq!(
        move_with("return owner[name]").refusal(),
        "Can't move: /main.src:5: the called function uses this name as a key of the module."
    );
    assert!(move_with("print name").moved().contains_key(GONG));
}

#[test]
fn should_refuse_a_member_that_uses_self_super_or_a_variable_of_its_file() {
    for (body, reason) in [
        ("return self.low", "the member uses `self`"),
        ("return super.low", "the member uses `super`"),
        (
            "return limit",
            "the member uses `limit`, a variable of its file",
        ),
    ] {
        let project = move_ring(
            &format!(
                "limit = 1\nBell.low = 1\nBell.|ring = function()\n    {body}\nend function\n"
            ),
            GONG_SOURCE,
            "print 1\n",
        );

        assert_eq!(
            project.refusal(),
            format!("Can't move: /lib/bell.src:6: {reason}.")
        );
    }
}

#[test]
fn should_refuse_uses_that_do_not_name_the_module() {
    for (main, line) in [
        ("b = new Bell\nprint b.ring\n", 3),
        ("b = Bell\nprint b.ring\n", 3),
        ("{ring} = Bell\nprint ring\n", 2),
    ] {
        let project = move_ring(
            "Bell.|ring = function()\n    return 1\nend function\n",
            GONG_SOURCE,
            &format!("#import Bell from \"lib/bell.src\"\n{main}"),
        );

        assert_eq!(
            project.refusal(),
            format!(
                "Can't move: /main.src:{line}: `ring` isn't used here through the name of its module."
            )
        );
    }
}

#[test]
fn should_refuse_a_member_that_another_one_overrides() {
    let project = move_ring(
        "Bell.|ring = function()\n    return 1\nend function\n",
        GONG_SOURCE,
        "#import Bell from \"lib/bell.src\"\nSmall = new Bell\nSmall.ring = function()\n    return 2\nend function\n",
    );

    assert_eq!(
        project.refusal(),
        "Can't move: /main.src:3: `Small.ring` and the member override one another."
    );
}

#[test]
fn should_refuse_a_member_that_shares_a_use_with_another_one() {
    let project = move_ring(
        "Bell.|ring = function()\n    return 1\nend function\n",
        GONG_SOURCE,
        "#import Bell from \"lib/bell.src\"\nHorn = {}\nHorn.ring = function()\n    return 2\nend function\nany = Horn\nif time then any = Bell\nprint any.ring\n",
    );

    assert_eq!(
        project.refusal(),
        "Can't move: /main.src:8: `any.ring` can also be `Horn.ring`."
    );
}

#[test]
fn should_refuse_a_computed_key() {
    let project = move_ring(
        "Bell.|ring = function()\n    return 1\nend function\n",
        GONG_SOURCE,
        "#import Bell from \"lib/bell.src\"\nkey = \"ring\"\nprint Bell[key]\n",
    );

    assert_eq!(
        project.refusal(),
        "Can't move: /main.src:3: the computed key can be `ring`."
    );
}

#[test]
fn should_tell_a_member_called_remove_from_the_one_of_a_map() {
    let project = move_ring(
        "Bell.|ring = 1\n\nBell.remove = function(index)\n    return index\nend function\n",
        GONG_SOURCE,
        "#import Bell from \"lib/bell.src\"\nindex = 1\nBell.remove(index)\nprint Bell.ring\n",
    );

    assert!(project.moved()["/main.src"].ends_with("Bell.remove(index)\nprint Gong.ring\n"));
}

#[test]
fn should_refuse_a_circle_of_two_modules() {
    let project = move_ring(
        "Bell.|ring = function()\n    return Bell.low\nend function\n\nBell.low = 1\n\nBell.twice = function()\n    return Bell.ring * 2\nend function\n",
        GONG_SOURCE,
        "print 1\n",
    );

    assert_eq!(
        project.refusal(),
        "Can't move: the modules would import each other in a circle: /lib/bell.src -> /sound/gong.src -> /lib/bell.src."
    );
}

#[test]
fn should_refuse_a_longer_circle() {
    let project = MoveProject::new(&[
        (BELL, "Bell = {}\nBell.|ring = 1\nmodule.exports = Bell\n"),
        (
            GONG,
            "#import Metal from \"../lib/metal.src\"\nGong = {\"metal\": Metal.iron}\nmodule.exports = Gong\n",
        ),
        (
            "/lib/metal.src",
            "#import Ore from \"ore.src\"\nMetal = {\"iron\": Ore.red}\nmodule.exports = Metal\n",
        ),
        (
            "/lib/ore.src",
            "#import Bell from \"bell.src\"\nOre = {\"red\": Bell.ring}\nmodule.exports = Ore\n",
        ),
    ]);

    assert_eq!(
        project.refusal(),
        "Can't move: the modules would import each other in a circle: /lib/ore.src -> /sound/gong.src -> /lib/metal.src -> /lib/ore.src."
    );
}

#[test]
fn should_refuse_files_that_are_no_modules() {
    let member = "Bell.|ring = 1\n";

    for (gong, refusal) in [
        (
            "Gong = {}\n",
            "1: the last statement of the file is not `module.exports = Name`",
        ),
        (
            "Gong = {}\nmodule.exports = Gong\nGong.size = 1\n",
            "3: the last statement of the file is not `module.exports = Name`",
        ),
        (
            "Gong = {}\nGong = {}\nmodule.exports = Gong\n",
            "2: `Gong` is declared a second time",
        ),
        (
            "Gong = 1\nmodule.exports = Gong\n",
            "2: the file doesn't declare `Gong = {}`",
        ),
        (
            "#include \"../main.src\"\nGong = {}\nmodule.exports = Gong\n",
            "1: a module that takes part in a move only has imports like `#import Name from \"path\"`",
        ),
    ] {
        assert_eq!(
            move_ring(member, gong, "print 1\n").refusal(),
            format!("Can't move: /sound/gong.src:{refusal}.")
        );
    }

    let source = MoveProject::new(&[(BELL, "Bell = {}\nBell.|ring = 1\n"), (GONG, GONG_SOURCE)]);

    assert_eq!(
        source.refusal(),
        "Can't move: /lib/bell.src:2: the last statement of the file is not `module.exports = Name`."
    );
}

#[test]
fn should_refuse_a_position_without_a_member_and_useless_targets() {
    let variable = move_ring("Bell.ring = 1\n", GONG_SOURCE, "|x = 1\n");
    let member = move_ring("Bell.|ring = 1\n", GONG_SOURCE, "print 1\n");

    assert_eq!(
        variable.refusal(),
        "Can't move: /main.src:1: there is no member that a module defines with `Name.member = value`."
    );
    assert_eq!(
        member.refusal_to(BELL),
        "Can't move: `ring` already stands in /lib/bell.src."
    );
    assert_eq!(
        member.refusal_to("/none.src"),
        "Can't move: /none.src is no file of the workspace."
    );
}

#[test]
fn should_refuse_a_name_that_means_something_else() {
    let in_use = move_ring(
        "Bell.|ring = 1\n",
        GONG_SOURCE,
        "#import Bell from \"lib/bell.src\"\nGong = 1\nprint Bell.ring\n",
    );
    let in_member = move_ring(
        "Bell.|ring = function(Gong)\n    return Bell.ring(Gong)\nend function\n",
        GONG_SOURCE,
        "print 1\n",
    );
    let in_target = MoveProject::new(&[
        (
            BELL,
            "#import Metal from \"metal.src\"\nBell = {}\nBell.|ring = Metal.iron\nmodule.exports = Bell\n",
        ),
        (
            "/lib/metal.src",
            "Metal = {\"iron\": 1}\nmodule.exports = Metal\n",
        ),
        (
            GONG,
            "Gong = {}\nGong.size = function(Metal)\n    return Metal\nend function\nmodule.exports = Gong\n",
        ),
    ]);

    assert_eq!(
        in_use.refusal(),
        "Can't move: /main.src:2: a variable has the name of the module `Gong`."
    );
    assert_eq!(
        in_member.refusal(),
        "Can't move: /lib/bell.src:3: the member has a variable with the name of the module `Gong`."
    );
    assert_eq!(
        in_target.refusal(),
        "Can't move: /sound/gong.src:2: `Metal` is something else here than the module of /lib/metal.src."
    );
}

#[test]
fn should_refuse_a_member_that_its_file_goes_on_building() {
    let project = move_ring(
        "Bell.|ring = {}\nBell.ring.loud = 1\n",
        GONG_SOURCE,
        "print 1\n",
    );

    assert_eq!(
        project.refusal(),
        "Can't move: /lib/bell.src:4: a statement of the module changes `ring`."
    );
}

#[test]
fn should_define_a_member_before_code_of_the_target_that_can_use_it() {
    let project = move_ring(
        "Bell.|ring = function()\n    return 1\nend function\n",
        "#import Bell from \"../lib/bell.src\"\nGong = {}\nGong.strike = function()\n    return Bell.ring\nend function\n\nGong.first = Gong.strike\n\nmodule.exports = Gong\n",
        "print 1\n",
    );

    assert_eq!(
        project.moved()[GONG],
        "Gong = {}\n\nGong.ring = function()\n    return 1\nend function\n\nGong.strike = function()\n    return Gong.ring\nend function\n\nGong.first = Gong.strike\n\nmodule.exports = Gong\n"
    );
}
#[test]
fn should_refuse_a_member_whose_comment_declares_a_type() {
    let project = move_ring(
        "// @type Loud\n// @property {number} level\nBell.|ring = {\"level\": 1}\n",
        GONG_SOURCE,
        "print 1\n",
    );

    assert_eq!(
        project.refusal(),
        "Can't move: /lib/bell.src:5: the comment of the member declares a type."
    );
}
