use std::collections::HashMap;

use greybel_core::{Dialect, ParserOptions};

use crate::support::snapshot::{render, render_invalid, render_valid};

#[test]
fn should_parse_every_script_fixture() {
    insta::glob!("fixtures/greybel/scripts/*.src", |path| {
        let source = std::fs::read_to_string(path).expect("a fixture");
        let options = ParserOptions::new(Dialect::Greybel);

        let rendered = render_valid(&source, &options);

        insta::assert_snapshot!(rendered);
    });
}

#[test]
fn should_report_every_error_fixture() {
    insta::glob!("fixtures/greybel/errors/*.src", |path| {
        let source = std::fs::read_to_string(path).expect("a fixture");
        let options = ParserOptions::new(Dialect::Greybel);

        let rendered = render_invalid(&source, &options);

        insta::assert_snapshot!(rendered);
    });
}

#[test]
fn should_resolve_if_directives_from_the_environment() {
    insta::glob!("fixtures/greybel/env/*.src", |path| {
        let source = std::fs::read_to_string(path).expect("a fixture");
        let environment: HashMap<String, String> =
            [("ENABLED", "true"), ("DISABLED", "false"), ("ZERO", "0")]
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .collect();
        let options = ParserOptions {
            filename: "main.src".to_owned(),
            environment,
            ..ParserOptions::new(Dialect::Greybel)
        };

        let rendered = render(&source, &options);

        insta::assert_snapshot!(rendered);
    });
}

#[test]
fn should_record_each_if_directive_with_the_branch_it_drops() {
    let source = "#if ENABLED\nx = 1\n#else\nx = 2\n#endif\n#if DISABLED\ny = 1\n#endif\n";
    let environment: HashMap<String, String> = [("ENABLED".to_owned(), "1".to_owned())].into();
    let options = ParserOptions {
        environment,
        ..ParserOptions::new(Dialect::Greybel)
    };

    let ast = greybel_core::ParseOutput::parse_unsafe(source, options).ast;
    let sites: Vec<(&str, bool, Option<&str>)> = ast
        .env_conditions
        .iter()
        .map(|site| {
            (
                site.name.as_str(),
                site.is_truthy,
                site.inactive_span
                    .map(|span| &source[span.start as usize..span.end as usize]),
            )
        })
        .collect();

    assert_eq!(
        sites,
        [
            ("ENABLED", true, Some("\nx = 2\n")),
            ("DISABLED", false, Some("\ny = 1\n")),
        ]
    );
}
