use std::collections::BTreeMap;

use greybel_core::{
    Ast, AstNode, ColumnSettings, ErrorKind, Grammar, Lexer, LineIndex, NodeId, NodeKind,
    ParseError, Parser, ParserOptions, PositionEncoding, Span,
};
use serde_json::{Value, json};

pub struct DialectSetup {
    pub name: &'static str,
    pub options: fn(&Value) -> ParserOptions,
    pub extra_outputs: fn(&Ast, ColumnSettings) -> BTreeMap<String, Vec<String>>,
}

/// Column computation matches the TypeScript implementation.
pub fn read_columns(case: &Value) -> ColumnSettings {
    ColumnSettings::new(
        PositionEncoding::Utf16,
        u32::try_from(case["tabWidth"].as_u64().unwrap_or(1))
            .expect("value fits the target integer type"),
    )
}

fn error_to_json(error: &ParseError, lines: &LineIndex, columns: ColumnSettings) -> Value {
    let range = error.range(lines, columns);

    json!({
        "message": error.message(),
        "code": error.code().as_u16(),
        "range": [[range.start.line, range.start.character], [range.end.line, range.end.character]],
        "hint": error.hint(),
    })
}

fn errors_to_json(errors: &[ParseError], lines: &LineIndex, columns: ColumnSettings) -> Value {
    Value::Array(
        errors
            .iter()
            .map(|error| error_to_json(error, lines, columns))
            .collect(),
    )
}

pub fn run_lexer(
    content: &str,
    grammar: &'static Grammar,
    columns: ColumnSettings,
    unsafe_mode: bool,
) -> Value {
    let lexer = Lexer::with_grammar(content, grammar);
    let lines = lexer.lines();
    let mut token_iter = if unsafe_mode {
        lexer.tokens_unsafe()
    } else {
        lexer.tokens()
    };
    let mut tokens = Vec::new();
    let mut result = serde_json::Map::new();

    for token in token_iter.by_ref() {
        match token {
            Ok(token) => tokens.push(Value::String(
                token.display(content, lines, columns).to_string(),
            )),
            Err(error) => {
                result.insert("error".into(), error_to_json(&error, lines, columns));
            }
        }
    }

    result.insert("tokens".into(), Value::Array(tokens));
    result.insert(
        "lexerErrors".into(),
        errors_to_json(token_iter.stream().errors(), lines, columns),
    );

    Value::Object(result)
}

fn count_namespace_kinds(ast: &Ast) -> Value {
    let mut counts = BTreeMap::<&str, u64>::new();

    for &id in ast.list(ast.scope().namespaces) {
        let id = match ast.kind(id) {
            NodeKind::Member(member) => member.identifier,
            _ => id,
        };

        if let NodeKind::Identifier(identifier) = ast.kind(id) {
            *counts.entry(identifier.kind.as_str()).or_default() += 1;
        }
    }

    json!(counts)
}

fn comments_to_json(ast: &Ast, columns: ColumnSettings) -> Value {
    let collect_texts = |spans: &[Span]| {
        spans
            .iter()
            .map(|&span| ast.slice(span))
            .collect::<Vec<_>>()
    };
    let mut entries: Vec<(u32, u32, &str, Value)> = Vec::new();
    let mut stack = vec![ast.root()];
    let mut visited_ids = std::collections::HashSet::<NodeId>::new();

    while let Some(id) = stack.pop() {
        if !visited_ids.insert(id) {
            continue;
        }

        let node = ast.node(id);

        if let Some(comments) = ast.node_comments(id) {
            let type_name = node.kind.type_name();
            let start = ast.lines().position(node.span.start, columns);

            let mut entry = json!({
                "type": type_name,
                "line": start.line,
                "character": start.character,
                "leading": collect_texts(&comments.leading_comments),
                "trailing": collect_texts(&comments.trailing_comments),
                "endTrailing": collect_texts(&comments.end_trailing_comments),
            });

            if !comments.open_bracket_comments.is_empty() {
                entry["openBracket"] = json!(collect_texts(&comments.open_bracket_comments));
            }

            if !comments.close_bracket_comments.is_empty() {
                entry["closeBracket"] = json!(collect_texts(&comments.close_bracket_comments));
            }

            entries.push((start.line, start.character, type_name, entry));
        }

        stack.extend(ast.children(id));
    }

    entries.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));

    Value::Array(entries.into_iter().map(|e| e.3).collect())
}

pub fn run_parser(case: &Value, dialect: &DialectSetup) -> Value {
    let columns = read_columns(case);
    let options = ParserOptions {
        preserve_comments: case["preserve"].as_bool().unwrap_or(false),
        strict_mode: case["strictMode"].as_bool().unwrap_or(false),

        mono_numbers: false,
        ..(dialect.options)(case)
    };
    let preserve_comments = options.preserve_comments;
    let content = case["content"].as_str().expect("content");
    let lexer = Lexer::with_grammar(content, options.grammar());
    let lines = lexer.lines().clone();
    let parser = Parser::from_lexer(&lexer, options);
    let mut result = serde_json::Map::new();

    let (ast, errors, lexer_errors) = if case["unsafe"].as_bool().unwrap_or(false) {
        let output = parser.parse_unsafe();

        (Some(output.ast), output.errors, output.lexer_errors)
    } else {
        match parser.parse() {
            Ok(ast) => (Some(ast), Vec::new(), Vec::new()),
            Err(error) => {
                result.insert("error".into(), error_to_json(&error, &lines, columns));

                let lexer_error = error.kind == ErrorKind::Lexer;
                let error_list = vec![error];

                if lexer_error {
                    (None, Vec::new(), error_list)
                } else {
                    (None, error_list, Vec::new())
                }
            }
        }
    };

    if let Some(ast) = ast {
        result.insert("dump".into(), Value::String(ast.dump(ast.root(), columns)));
        result.insert("namespaces".into(), count_namespace_kinds(&ast));
        result.insert("literals".into(), json!(ast.literals.len()));
        result.insert("definitions".into(), json!(ast.scope().definitions.len()));
        result.insert(
            "extras".into(),
            json!((dialect.extra_outputs)(&ast, columns)),
        );
        if preserve_comments {
            result.insert("comments".into(), comments_to_json(&ast, columns));
        }
    }

    result.insert("errors".into(), errors_to_json(&errors, &lines, columns));
    result.insert(
        "lexerErrors".into(),
        errors_to_json(&lexer_errors, &lines, columns),
    );

    Value::Object(result)
}
