use greybel_documents_fs_provider::FsProvider;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_test_support::future::block_on;
use greybel_transpiler::{
    BeautifyOptions, BuildMode, MultilineStringStyle, TranspileOptions, Transpiler, UglifyOptions,
};

use crate::support::greybel::{build_modes, create_fixtures, options, transpile_project};
use crate::support::without_obfuscation;

#[test]
fn should_transpile_every_script_in_every_mode() {
    insta::glob!("fixtures/greybel/scripts/*.src", |path| {
        let source = std::fs::read_to_string(path).expect("script");
        let modes = build_modes();

        let out = create_fixtures().render_sections(modes, |options| {
            Transpiler::new(&options).transpile(&source)
        });

        insta::assert_snapshot!(out);
    });
}

#[test]
fn should_bundle_every_script_in_every_mode() {
    insta::glob!("fixtures/greybel/{scripts,special}/*.src", |path| {
        let modes = build_modes().map(|(title, options)| (title, without_obfuscation(options)));

        let out =
            create_fixtures().render_sections(modes, |options| transpile_project(path, &options));

        insta::assert_snapshot!(out);
    });
}

#[test]
fn should_reject_unsupported_sugar_in_strict_mode() {
    insta::glob!("fixtures/greybel/scripts/strict-mode.src", |path| {
        let source = std::fs::read_to_string(path).expect("script");
        let cases = build_modes()
            .into_iter()
            .take(3)
            .flat_map(|(title, options)| {
                let options = TranspileOptions {
                    strict_mode: true,
                    ..without_obfuscation(options)
                };
                [
                    (format!("direct, {title}"), (false, options.clone())),
                    (format!("bundle, {title}"), (true, options)),
                ]
            });

        let out = create_fixtures().render_sections(cases, |(is_bundle, options)| {
            if is_bundle {
                transpile_project(path, &options)
            } else {
                Transpiler::new(&options).transpile(&source)
            }
        });

        insta::assert_snapshot!(out);
    });
}

#[test]
fn should_transpile_the_same_with_an_async_provider() {
    insta::glob!("fixtures/greybel/{scripts,special}/*.src", |path| {
        let options = without_obfuscation(options(BuildMode::Uglify(UglifyOptions::default())));
        let entry = FsProvider::create_uri(path);
        let transpiler = Transpiler::new(&options);
        let sync_result = transpiler.transpile_project(&entry, &FsProvider::default());

        let async_result =
            block_on(transpiler.transpile_project_async(&entry, &FsProvider::default()));

        assert_eq!(
            sync_result.map_err(|error| error.to_string()),
            async_result.map_err(|error| error.to_string()),
            "{entry}"
        );
    });
}

#[test]
fn should_retain_multiline_strings_when_asked() {
    let source = "a = \"one\ntwo\"\n";
    let options = TranspileOptions {
        mode: BuildMode::Beautify(BeautifyOptions::default()),
        retain_multiline_strings: true,
        ..TranspileOptions::default()
    };

    let output = Transpiler::new(&options)
        .transpile(source)
        .expect("a transpiled script");

    assert_eq!(output, "a = \"one\ntwo\"");
}

#[test]
fn should_replace_multiline_strings_in_project_builds() {
    let mut provider = MemoryProvider::new();

    provider.insert("/project/main.src", "print \"one\ntwo\"");

    let outputs = Transpiler::new(&without_obfuscation(TranspileOptions {
        dialect: greybel_core::Dialect::GreyScript,
        ..TranspileOptions::default()
    }))
    .transpile_project(&MemoryProvider::create_uri("/project/main.src"), &provider)
    .expect("a project build");

    assert_eq!(
        outputs[0].code,
        "print(\"one¶two\".replace(\"¶\",char(10)))"
    );

    greybel_core::Ast::parse(
        &outputs[0].code,
        greybel_core::ParserOptions {
            strict_mode: true,
            ..greybel_core::ParserOptions::new(greybel_core::Dialect::GreyScript)
        },
    )
    .expect("Grey Hack accepts the built source");
}

#[test]
fn should_join_multiline_strings_when_asked() {
    let source = "a = \"one\n\ntwo\"\nprint \"x\ny\".len\n";
    let options = TranspileOptions {
        multiline_string_style: MultilineStringStyle::Join,
        ..TranspileOptions::default()
    };

    let output = Transpiler::new(&options)
        .transpile(source)
        .expect("a transpiled script");

    assert_eq!(
        output,
        "__MSTR=function(lines)\nreturn lines.join(char(10))\nend function\na=__MSTR([\"one\",\"\",\"two\"])\nprint(__MSTR([\"x\",\"y\"]).len)"
    );
}

#[test]
fn should_write_line_breaks_of_injected_files_in_the_multiline_string_style() {
    let mut provider = MemoryProvider::new();

    provider.insert(
        "/project/main.src",
        "a = #inject \"lines.txt\";\nb = \"x\" - #inject \"lines.txt\";",
    );
    provider.insert("/project/lines.txt", "say \"one\"\r\ntwo\n");

    let build = |options: TranspileOptions| {
        let outputs = Transpiler::new(&without_obfuscation(options))
            .transpile_project(&MemoryProvider::create_uri("/project/main.src"), &provider)
            .expect("a project build");

        outputs[0].code.clone()
    };
    let build_in_style = |multiline_string_style| {
        build(TranspileOptions {
            multiline_string_style,
            ..TranspileOptions::default()
        })
    };

    assert_eq!(
        build_in_style(MultilineStringStyle::Replace),
        "a=\"say \"\"one\"\"¶two¶\".replace(\"¶\",char(10))\nb=\"x\"-\"say \"\"one\"\"¶two¶\".replace(\"¶\",char(10))"
    );
    assert_eq!(
        build_in_style(MultilineStringStyle::Concatenation),
        "__NL=char(10)\na=\"say \"\"one\"\"\"+__NL+\"two\"+__NL\nb=\"x\"-(\"say \"\"one\"\"\"+__NL+\"two\"+__NL)"
    );
    assert_eq!(
        build_in_style(MultilineStringStyle::Join),
        "__MSTR=function(lines)\nreturn lines.join(char(10))\nend function\na=__MSTR([\"say \"\"one\"\"\",\"two\",\"\"])\nb=\"x\"-__MSTR([\"say \"\"one\"\"\",\"two\",\"\"])"
    );
    assert_eq!(
        build(TranspileOptions {
            retain_multiline_strings: true,
            ..TranspileOptions::default()
        }),
        "a=\"say \"\"one\"\"\r\ntwo\n\"\nb=\"x\"-\"say \"\"one\"\"\r\ntwo\n\""
    );
}

#[test]
fn should_omit_the_multiline_string_helper_for_injected_files_without_line_breaks() {
    let mut provider = MemoryProvider::new();

    provider.insert("/project/main.src", "a = #inject \"line.txt\";");
    provider.insert("/project/line.txt", "one");

    for multiline_string_style in [
        MultilineStringStyle::Concatenation,
        MultilineStringStyle::Join,
    ] {
        let outputs = Transpiler::new(&TranspileOptions {
            multiline_string_style,
            ..TranspileOptions::default()
        })
        .transpile_project(&MemoryProvider::create_uri("/project/main.src"), &provider)
        .expect("a project build");

        assert_eq!(outputs[0].code, "a=\"one\"");
    }
}

#[test]
fn should_refuse_export_outside_a_module() {
    let mut provider = MemoryProvider::new();

    provider.insert(
        "/project/entry.src",
        "export result = function()\n\treturn 42\nend function\nprint(result)",
    );
    provider.insert(
        "/project/main.src",
        "#import lib from \"lib.src\"\nprint lib.result + lib.size",
    );
    provider.insert(
        "/project/lib.src",
        "#include \"lib_part.src\"\nexport result = 42",
    );
    provider.insert("/project/lib_part.src", "export size = 1");
    provider.insert("/project/including.src", "#include \"part.src\"");
    provider.insert("/project/part.src", "x = 1\nexport class Part\nend class");

    let options = TranspileOptions::default();
    let transpiler = Transpiler::new(&options);
    let build = |path: &str| {
        transpiler
            .transpile_project(&MemoryProvider::create_uri(path), &provider)
            .map(|outputs| outputs.len())
            .map_err(|error| error.to_string())
    };
    let message = "`export` only works in a module loaded with `#import`; here it runs in the main program, which has no `module`.";

    assert_eq!(
        build("/project/entry.src"),
        Err(format!("/project/entry.src:1:1: {message}"))
    );
    assert_eq!(
        build("/project/including.src"),
        Err(format!("/project/part.src:2:1: {message}"))
    );
    assert_eq!(build("/project/main.src"), Ok(1));
}

#[test]
fn should_write_const_enum_values_across_files() {
    let mut provider = MemoryProvider::new();

    provider.insert(
        "/project/main.src",
        "show = function\n  print Port.Ssh\nend function\n#include \"ports.src\"\nimport_code(\"lib.src\")\nimport_code(\"other.src\")\nshow",
    );
    provider.insert(
        "/project/ports.src",
        "const enum Port\n  Ssh = 22\n  Name = \"web\"\nend enum",
    );
    provider.insert("/project/lib.src", "print Port.Name");
    provider.insert(
        "/project/other.src",
        "print Port.Name\nf = function(Port)\n  return Port.Ssh\nend function",
    );

    let outputs = Transpiler::new(&without_obfuscation(TranspileOptions {
        dialect: greybel_core::Dialect::GreyScript,
        ..TranspileOptions::default()
    }))
    .transpile_project(&MemoryProvider::create_uri("/project/main.src"), &provider)
    .expect("a build");
    let (main_code, lib_code, other_code) = (&outputs[0].code, &outputs[1].code, &outputs[2].code);

    assert!(main_code.contains("print(22)"), "{main_code}");
    assert!(lib_code.contains("print(\"web\")"), "{lib_code}");
    assert!(
        other_code.contains("print(Port.Name)") && other_code.contains("return Port.Ssh"),
        "{other_code}"
    );
}

#[test]
fn should_call_natives_through_aliases_in_uglify_builds() {
    let source = "f = function(range)\n  return range\nend function\nprint \"a\"\nprint \"b\"\nprint(@print)\nprint(range(1, 2) + range(3, 4) + range(5, 6))\nglobals.typeof = 1\nprint(typeof(1) + typeof(2) + typeof(3) + typeof(4))\nprint(get_shell)\n";
    let options = TranspileOptions {
        mode: BuildMode::Uglify(UglifyOptions::default()),
        native_functions: ["print", "range", "typeof", "get_shell"]
            .map(str::to_owned)
            .to_vec(),
        obfuscation: false,
        ..TranspileOptions::default()
    };

    let transpile = |source: &str| {
        Transpiler::new(&options)
            .transpile(source)
            .expect("a transpiled script")
    };

    assert_eq!(
        transpile(source),
        "globals.I=globals\nI.L=@print\nJ=function(range)\nreturn range\nend function\nL(\"a\")\nL(\"b\")\nL(@L)\nL(range(1,2)+range(3,4)+range(5,6))\nI.typeof=1\nL(typeof(1)+typeof(2)+typeof(3)+typeof(4))\nL(get_shell)"
    );
    assert_eq!(
        transpile("k = \"x\"\nglobals[k] = 1\nprint 1\nprint 2\nprint 3\nprint 4\n"),
        "globals.I=globals\nJ=\"x\"\nI[J]=1\nprint(1)\nprint(2)\nprint(3)\nprint(4)"
    );
}
