use crate::support::module_project::{BELL, GONG, ModuleProject};

/// A module with the function `Bell.ring` and the last function that calls it.
fn bell(function: &str, last: &str) -> String {
    format!("Bell = {{}}\n\nBell.|ring = {function}\n\n{last}module.exports = Bell\n")
}

fn project(function: &str, main: &str) -> ModuleProject {
    ModuleProject::new(&[
        (BELL, &bell(function, "Bell.stop = 1\n\n")),
        (
            GONG,
            "Gong = {}\n\nGong.hit = function(a, b)\n    print a\n    return b\nend function\n\nmodule.exports = Gong\n",
        ),
        (
            "/main.src",
            &format!("#import Bell from \"lib/bell.src\"\n{main}"),
        ),
    ])
}

/// The code of the main file, which still uses `Bell`, after inlining.
fn inline(function: &str, main: &str) -> String {
    let project = project(function, &format!("{main}\nprint Bell.stop\n"));
    let text = project.inlined().remove("/main.src").expect("a change");

    text.strip_prefix("#import Bell from \"lib/bell.src\"\n")
        .and_then(|text| text.strip_suffix("\nprint Bell.stop\n"))
        .unwrap_or_else(|| panic!("{text}"))
        .to_owned()
}

fn refuse(function: &str, main: &str) -> String {
    project(function, main).inline_refusal()
}

#[test]
fn should_replace_calls_and_delete_the_function_with_its_comment() {
    let project = ModuleProject::new(&[
        (
            BELL,
            "// About bells.\n#import Metal from \"metal.src\"\n#import Ore from \"ore.src\"\n\nBell = {}\n\n// Rings n times.\n// @param {number} n\n// @returns {number}\nBell.|ring = function(n)\n    return Metal.strike(n, 1)\nend function\n\nBell.both = function(a)\n    return Bell.ring(a) + Bell.ring(Ore.size)\nend function\n\nmodule.exports = Bell\n",
        ),
        (
            "/lib/metal.src",
            "Metal = {}\n\nMetal.strike = function(a, b)\n    return a + b\nend function\n\nmodule.exports = Metal\n",
        ),
        (
            "/lib/ore.src",
            "Ore = {}\nOre.size = 2\nmodule.exports = Ore\n",
        ),
        (
            "/main.src",
            "#import Bell from \"lib/bell.src\"\n\nprint Bell.ring(1)\nBell.ring(2)\n",
        ),
        (
            "/other.src",
            "#import Bell from \"lib/bell.src\"\n#import Metal from \"lib/metal.src\"\nprint Bell.both(Bell.ring(3))\nprint Metal.strike(1, 2)\n",
        ),
    ]);
    let inlined = project.inlined();

    assert_eq!(
        inlined.keys().copied().collect::<Vec<_>>(),
        [BELL, "/main.src", "/other.src"]
    );
    assert_eq!(
        inlined[BELL],
        "// About bells.\n#import Metal from \"metal.src\"\n#import Ore from \"ore.src\"\n\nBell = {}\n\nBell.both = function(a)\n    return Metal.strike(a, 1) + Metal.strike(Ore.size, 1)\nend function\n\nmodule.exports = Bell\n"
    );
    assert_eq!(
        inlined["/main.src"],
        "#import Metal from \"lib/metal.src\"\n\nprint Metal.strike(1, 1)\nMetal.strike(2, 1)\n"
    );
    assert_eq!(
        inlined["/other.src"],
        "#import Bell from \"lib/bell.src\"\n#import Metal from \"lib/metal.src\"\nprint Bell.both(Metal.strike(3, 1))\nprint Metal.strike(1, 2)\n"
    );
}

#[test]
fn should_remove_the_imports_that_only_the_function_used() {
    let project = ModuleProject::new(&[
        (
            BELL,
            "#import Gong from \"../sound/gong.src\"\n\nBell = {}\n\n// @param {Gong} gong\nBell.|ring = function(gong)\n    return Gong.size + gong.size\nend function\n\nmodule.exports = Bell\n",
        ),
        (
            GONG,
            "// @type Gong\n// @property {number} size\n\nGong = {}\nGong.size = 1\nmodule.exports = Gong\n",
        ),
        (
            "/main.src",
            "#import Bell from \"lib/bell.src\"\n#import Gong from \"sound/gong.src\"\nprint Bell.ring(Gong)\n",
        ),
    ]);
    let inlined = project.inlined();

    assert_eq!(inlined[BELL], "\nBell = {}\n\nmodule.exports = Bell\n");
    assert_eq!(
        inlined["/main.src"],
        "#import Gong from \"sound/gong.src\"\nprint Gong.size + Gong.size\n"
    );
}

#[test]
fn should_add_parentheses_only_where_the_operators_need_them() {
    let sum = "function(a, b)\n    return a + b\nend function";
    let product = "function(a, b)\n    return a * b\nend function";
    let size = "function(a)\n    return a.len\nend function";

    for (function, call, expected) in [
        (sum, "x = Bell.ring(1, 2)", "x = 1 + 2"),
        (sum, "x = Bell.ring(1, 2) + 3", "x = 1 + 2 + 3"),
        (sum, "x = 3 - Bell.ring(1, 2)", "x = 3 - (1 + 2)"),
        (sum, "x = 3 * Bell.ring(1, 2)", "x = 3 * (1 + 2)"),
        (sum, "x = [Bell.ring(1, 2), 3]", "x = [1 + 2, 3]"),
        (sum, "x = -Bell.ring(1, 2)", "x = -(1 + 2)"),
        (sum, "x = Bell.ring(1, 2) == 3", "x = 1 + 2 == 3"),
        (sum, "x = not Bell.ring(1, 2)", "x = not 1 + 2"),
        (sum, "x = Bell.ring(1, -2)", "x = 1 + -2"),
        (sum, "x = Bell.ring(1, 2 - 3)", "x = 1 + (2 - 3)"),
        (sum, "x = Bell.ring(1 == 2, 3)", "x = (1 == 2) + 3"),
        (product, "x = Bell.ring(1 + 2, 3)", "x = (1 + 2) * 3"),
        (product, "x = Bell.ring(1 * 2, 3)", "x = 1 * 2 * 3"),
        (product, "x = Bell.ring(1, 2) + 3", "x = 1 * 2 + 3"),
        (
            size,
            "x = Bell.ring(\"a\" + \"b\")",
            "x = (\"a\" + \"b\").len",
        ),
        (size, "x = Bell.ring(\"a\")[0]", "x = \"a\".len[0]"),
        (
            sum,
            "x = Bell.ring(Bell.ring(1, 2), Bell.ring(3, 4))",
            "x = 1 + 2 + (3 + 4)",
        ),
        (sum, "print Bell.ring((1 + 2), 3)", "print (1 + 2) + 3"),
    ] {
        assert_eq!(inline(function, call), expected, "{call}");
    }
}

#[test]
fn should_write_the_default_values_of_arguments_that_are_left_out() {
    let function = "function(a, b = 2, c)\n    return [a, b, c, -b]\nend function";

    assert_eq!(inline(function, "x = Bell.ring(1)"), "x = [1, 2, null, -2]");
    assert_eq!(
        inline(function, "x = Bell.ring(1, 3, 4)"),
        "x = [1, 3, 4, -3]"
    );
    assert_eq!(
        inline(
            "function(a = -1)\n    return a * 2 - a\nend function",
            "x = Bell.ring"
        ),
        "x = -1 * 2 - -1"
    );
}

#[test]
fn should_replace_calls_without_parentheses() {
    let function = "function()\n    return Bell.stop + 1\nend function";

    assert_eq!(
        inline(
            function,
            "x = Bell.ring\ny = Bell.ring * 2\nprint [Bell.ring]"
        ),
        "x = Bell.stop + 1\ny = (Bell.stop + 1) * 2\nprint [Bell.stop + 1]"
    );
    assert_eq!(
        inline(
            "function(a)\n    return print(a)\nend function",
            "Bell.ring \"x\"\nBell.ring"
        ),
        "print(\"x\")\nprint(null)"
    );
}

#[test]
fn should_replace_statements_by_a_single_call() {
    let function = "function(a)\n    print \"<\" + a + \">\"\nend function";

    assert_eq!(
        inline(
            function,
            "Bell.ring(1)\nif 1 then Bell.ring(2) else Bell.ring(3)"
        ),
        "print \"<\" + 1 + \">\"\nif 1 then print \"<\" + 2 + \">\" else print \"<\" + 3 + \">\""
    );
    assert_eq!(
        inline("function()\n    Bell.stop\nend function", "Bell.ring"),
        "Bell.stop"
    );
    assert_eq!(
        refuse(function, "x = Bell.ring(1)\n"),
        "/main.src:2: `ring` returns nothing, and its result is used."
    );
    assert_eq!(
        refuse(
            "function(a)\n    return a + 1\nend function",
            "Bell.ring(1)\n"
        ),
        "/main.src:2: the result of `ring` isn't used, and its expression is no call."
    );
}

#[test]
fn should_keep_functions_that_the_expression_hands_on() {
    let function = "function(items, each)\n    return [items, @each]\nend function";

    assert_eq!(
        inline(
            function,
            "one = function(x)\n    return x\nend function\nx = Bell.ring([1], @one)"
        ),
        "one = function(x)\n    return x\nend function\nx = [[1], @one]"
    );
    assert_eq!(
        refuse(
            "function(each)\n    return [each]\nend function",
            "one = function(x)\n    return x\nend function\nx = Bell.ring(@one)\n"
        ),
        "/main.src:5: the function calls `each`, which gets a function."
    );
    assert_eq!(
        refuse(
            "function(each)\n    return each(1)\nend function",
            "print Bell.ring(1)\n"
        ),
        "/lib/bell.src:4: the function calls its parameter."
    );
}

#[test]
fn should_refuse_arguments_with_effects_that_would_change() {
    let hit = "next = function()\n    globals.count = globals.count + 1\n    return globals.count\nend function\n";

    for (body, call, refusal) in [
        (
            "1",
            "Bell.ring(next)",
            "the function leaves `a` unused, and this argument can have an effect",
        ),
        (
            "a + a",
            "Bell.ring(next)",
            "the function uses `a` 2 times, and this argument isn't a plain value",
        ),
        (
            "[a, a]",
            "Bell.ring([1])",
            "the function uses `a` 2 times, and this argument isn't a plain value",
        ),
        (
            "b and a",
            "Bell.ring(next, 1)",
            "the function uses `a` under a condition, and this argument can have an effect",
        ),
        (
            "globals.count + a",
            "Bell.ring(next)",
            "the function does something else before it uses `a`, and this argument can depend on that",
        ),
        (
            "[time, a]",
            "Bell.ring(globals.count)",
            "the function does something else before it uses `a`, and this argument can depend on that",
        ),
        (
            "[b, a]",
            "Bell.ring(next, globals.count)",
            "the function uses `b` before `a`, and the arguments can depend on each other",
        ),
        (
            "[b, a]",
            "Bell.ring(next, next)",
            "the function uses `b` before `a`, and the arguments can depend on each other",
        ),
    ] {
        let function = format!("function(a, b)\n    return {body}\nend function");

        assert_eq!(
            refuse(&function, &format!("{hit}x = {call}\n")),
            format!("/main.src:6: {refusal}."),
            "{body} {call}"
        );
    }
}

#[test]
fn should_keep_arguments_whose_order_makes_no_difference() {
    let hit = "next = function()\n    globals.count = globals.count + 1\n    return globals.count\nend function\n";
    let swap = "function(a, b)\n    return [b, a]\nend function";

    for (function, call, expected) in [
        (swap, "x = Bell.ring(next, 1)", "x = [1, next]"),
        (
            swap,
            "x = Bell.ring(globals.a, globals.b)",
            "x = [globals.b, globals.a]",
        ),
        (
            "function(a)\n    return a + a\nend function",
            "x = Bell.ring(globals.a)",
            "x = globals.a + globals.a",
        ),
        (
            "function(a)\n    return 1\nend function",
            "x = Bell.ring(\"a\".len + 2)",
            "x = 1",
        ),
        (
            "function(a)\n    return str(a)\nend function",
            "x = Bell.ring(next)",
            "x = str(next)",
        ),
    ] {
        assert_eq!(
            inline(
                function,
                &format!("{hit}globals.a = 1\nglobals.b = 2\n{call}")
            ),
            format!("{hit}globals.a = 1\nglobals.b = 2\n{expected}"),
        );
    }
}

#[test]
fn should_refuse_a_function_that_is_used_as_a_value() {
    let function = "function(a)\n    return a\nend function";

    for (line, refusal) in [
        ("f = @Bell.ring", "`ring` is handed on as a value"),
        ("x = [1, @Bell.ring]", "`ring` is handed on as a value"),
        ("x = @Bell.ring == 1", "`ring` is handed on as a value"),
        ("x = new Bell.ring", "`ring` is handed on as a value"),
        ("Bell.ring = 1", "`ring` is replaced here"),
        (
            "f = Bell[\"ring\"]",
            "`ring` is used through its name in quotation marks",
        ),
        (
            "x = Bell.hasIndex(\"ring\")",
            "`ring` is used through its name in quotation marks",
        ),
        (
            "x = Bell.ring(1, 2)",
            "`ring` gets more arguments than it has parameters",
        ),
        (
            "for key in [\"ring\"]\n  print Bell[key]\nend for",
            "the computed key can be `ring`",
        ),
    ] {
        let refused = refuse(function, &format!("{line}\n"));

        assert!(
            refused.starts_with("/main.src:") && refused.ends_with(&format!(": {refusal}.")),
            "{line}: {refused}"
        );
    }
}

#[test]
fn should_refuse_functions_that_need_their_place() {
    for (function, refusal) in [
        ("1", "3: the member is no function"),
        (
            "function(a)\n    b = a\n    return b\nend function",
            "3: the body has more or less than one statement",
        ),
        (
            "function(a)\n    if a then return 1\nend function",
            "4: the body is neither one `return` of an expression nor one call",
        ),
        (
            "function(a)\n    return\nend function",
            "4: the function returns nothing",
        ),
        (
            "function(a)\n    // Why.\n    return a\nend function",
            "4: a comment stands in the function",
        ),
        (
            "function(a)\n    return self.stop\nend function",
            "4: the function uses `self`",
        ),
        (
            "function(a)\n    return super.ring(a)\nend function",
            "4: the function uses `super`",
        ),
        (
            "function(a)\n    return outer.x\nend function",
            "4: the function uses `outer`",
        ),
        (
            "function(a)\n    return locals.a\nend function",
            "4: the function uses `locals`",
        ),
        (
            "function(a)\n    return Bell.ring(a - 1)\nend function",
            "4: `ring` calls itself",
        ),
        (
            "function(a)\n    return loud + a\nend function\nloud = 2",
            "4: the function uses `loud`, a variable of its file",
        ),
    ] {
        assert_eq!(refuse(function, "print 1\n"), format!("{BELL}:{refusal}."));
    }
}

#[test]
fn should_refuse_names_that_mean_something_else_at_the_call() {
    assert_eq!(
        refuse(
            "function(a)\n    return str(a)\nend function",
            "f = function(str)\n    return Bell.ring(str)\nend function\n"
        ),
        "/main.src:2: a variable would take the place of the `str` in the function."
    );

    let gong = "#import Gong from \"../sound/gong.src\"\n";

    for (main, refusal) in [
        (
            "f = function(Gong)\n    return Bell.ring(Gong)\nend function\n",
            "a variable would take the place of the `Gong` in the function",
        ),
        (
            "print Gong\nprint Bell.ring(1)\n",
            "`Gong` is something else here than the module of /sound/gong.src",
        ),
    ] {
        let project = ModuleProject::new(&[
            (
                BELL,
                &(gong.to_owned()
                    + &bell("function(a)\n    return Gong.size + a\nend function", "")),
            ),
            (GONG, "Gong = {}\nGong.size = 1\nmodule.exports = Gong\n"),
            (
                "/main.src",
                &format!("#import Bell from \"lib/bell.src\"\n{main}"),
            ),
        ]);

        assert_eq!(project.inline_refusal(), format!("/main.src:2: {refusal}."));
    }
}

#[test]
fn should_refuse_possible_uses_on_values_of_unknown_type() {
    assert_eq!(
        refuse(
            "function(a)\n    return a\nend function",
            "f = function(x)\n    return x.ring(1)\nend function\nprint Bell.ring(1)\n"
        ),
        "/main.src:3: this `ring` belongs to a value of unknown type."
    );
}

#[test]
fn should_refuse_to_lose_what_only_the_comment_says() {
    let with_comment = |comment: &str, body: &str| {
        ModuleProject::new(&[
            (
                BELL,
                &format!(
                    "Bell = {{}}\n\n{comment}\nBell.|ring = function(a)\n    return {body}\nend function\n\nmodule.exports = Bell\n"
                ),
            ),
            (
                "/main.src",
                "#import Bell from \"lib/bell.src\"\nprint Bell.ring(1)\n",
            ),
        ])
    };

    assert_eq!(
        with_comment("// @returns {a is number}", "a == 1").inline_refusal(),
        "/lib/bell.src:3: a call of the function tells the type of its argument."
    );
    assert_eq!(
        with_comment("// @returns {number}", "a.size").inline_refusal(),
        "/lib/bell.src:5: only the comment of the function tells the type of its result."
    );
}
