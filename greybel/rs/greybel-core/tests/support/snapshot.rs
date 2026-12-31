use std::fmt::Write;

use greybel_core::{ColumnSettings, LineIndex, ParseError, Parser, ParserOptions};

fn render_errors(report: &mut String, title: &str, errors: &[ParseError], lines: &LineIndex) {
    if errors.is_empty() {
        return;
    }

    writeln!(report, "--- {title}").unwrap();
    for error in errors {
        let range = error.range(lines, ColumnSettings::default());

        writeln!(
            report,
            "{range} {:?}({}): {}",
            error.code(),
            error.code().as_u16(),
            error.message()
        )
        .unwrap();
        if let Some(hint) = error.hint() {
            writeln!(report, "    hint: {hint}").unwrap();
        }
    }
}

#[must_use]
pub fn render_strict(source: &str, options: &ParserOptions) -> String {
    match Parser::new(source, options.clone()).parse() {
        Ok(ast) => format!("ok\n{}\n", ast.dump(ast.root(), ColumnSettings::default())),
        Err(error) => {
            let mut report = String::new();

            render_errors(&mut report, "error", &[error], &LineIndex::new(source));

            report
        }
    }
}

#[must_use]
pub fn render(source: &str, options: &ParserOptions) -> String {
    let mut report = String::new();

    match Parser::new(source, options.clone()).parse() {
        Ok(_) => report.push_str("--- strict: ok\n"),
        Err(error) => render_errors(&mut report, "strict", &[error], &LineIndex::new(source)),
    }

    let output = Parser::new(source, options.clone()).parse_unsafe();
    let ast = &output.ast;

    writeln!(
        report,
        "--- tree\n{}",
        ast.dump(ast.root(), ColumnSettings::default())
    )
    .unwrap();
    render_errors(&mut report, "errors", &output.errors, ast.lines());
    render_errors(
        &mut report,
        "lexer errors",
        &output.lexer_errors,
        ast.lines(),
    );

    report
}

#[must_use]
pub fn render_valid(source: &str, options: &ParserOptions) -> String {
    let lines = LineIndex::new(source);
    let format_error =
        |error: &ParseError| format!("{} {error}", error.range(&lines, ColumnSettings::default()));
    let ast = Parser::new(source, options.clone())
        .parse()
        .unwrap_or_else(|error| panic!("{}", format_error(&error)));
    let unsafe_output = Parser::new(source, options.clone()).parse_unsafe();

    if let Some(error) = unsafe_output.all_errors().next() {
        panic!("unsafe: {}", format_error(error));
    }

    let dump = ast.dump(ast.root(), ColumnSettings::default());

    assert_eq!(
        dump,
        unsafe_output
            .ast
            .dump(unsafe_output.ast.root(), ColumnSettings::default()),
        "trees differ"
    );

    dump
}

#[must_use]
pub fn render_invalid(source: &str, options: &ParserOptions) -> String {
    let report = render(source, options);

    assert!(
        !report.starts_with("--- strict: ok"),
        "parses without error"
    );

    report
}
