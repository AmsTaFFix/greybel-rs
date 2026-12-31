use greybel_core::{Ast, Dialect, ParserOptions};

pub fn parse_reported_line(source: &str) -> u32 {
    let options = ParserOptions {
        strict_mode: true,
        ..ParserOptions::new(Dialect::GreyScript)
    };

    Ast::parse(source, options)
        .unwrap_err()
        .reported_line
        .expect("a reported line")
}
