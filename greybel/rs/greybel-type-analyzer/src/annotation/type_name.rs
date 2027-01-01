use std::cell::LazyCell;

use greybel_core::{Ast, Span};
use greybel_symbols::annotations::{TAG_PREFIX, Tag};

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

pub(crate) fn type_name_at(ast: &Ast, offset: u32) -> Option<Span> {
    let source = ast.source().as_bytes();
    let mut start = offset as usize;
    let mut end = offset as usize;

    while start > 0 && is_name_byte(source[start - 1]) {
        start -= 1;
    }

    while end < source.len() && is_name_byte(source[end]) {
        end += 1;
    }

    if start == end || source[start].is_ascii_digit() {
        return None;
    }

    let span = Span::new(u32::try_from(start).ok()?, u32::try_from(end).ok()?);

    is_type_position(ast, &ast.type_spans(), span).then_some(span)
}

pub(crate) fn type_name_uses(ast: &Ast, name: &str) -> Vec<Span> {
    let source = ast.source();
    let bytes = source.as_bytes();
    let type_spans = LazyCell::new(|| ast.type_spans());

    source
        .match_indices(name)
        .filter_map(|(start, _)| {
            let end = start + name.len();
            let is_word = (start == 0 || !is_name_byte(bytes[start - 1]))
                && bytes.get(end).is_none_or(|&byte| !is_name_byte(byte));

            if !is_word {
                return None;
            }

            let span = Span::new(u32::try_from(start).ok()?, u32::try_from(end).ok()?);

            is_type_position(ast, &type_spans, span).then_some(span)
        })
        .collect()
}

fn is_type_position(ast: &Ast, type_spans: &[Span], span: Span) -> bool {
    let contains = |outer: Span| outer.start <= span.start && span.end <= outer.end;

    type_spans.iter().copied().any(contains)
        || ast
            .comments
            .iter()
            .any(|comment| contains(comment.span) && is_comment_type(ast, comment.span, span))
}

fn is_comment_type(ast: &Ast, comment: Span, name: Span) -> bool {
    let source = ast.source();
    let line_start = source[comment.start as usize..name.start as usize]
        .rfind('\n')
        .map_or(comment.start as usize, |index| {
            comment.start as usize + index + 1
        });
    let line_end = source[name.end as usize..comment.end as usize]
        .find('\n')
        .map_or(comment.end as usize, |index| name.end as usize + index);
    let before = &source[line_start..name.start as usize];
    let after = &source[name.end as usize..line_end];

    if before
        .rfind('{')
        .is_some_and(|open| before.rfind('}').is_none_or(|close| close < open))
        && after.contains('}')
    {
        return true;
    }

    let Some(tag) = before.rfind(TAG_PREFIX).map(|at| &before[at + 1..]) else {
        return false;
    };
    let (tag, tail) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));

    match Tag::parse(tag) {
        Some(Tag::Type | Tag::VirtualType) => tail.trim().is_empty(),
        Some(Tag::Extends) => {
            tail.trim().is_empty() || tail.matches('<').count() > tail.matches('>').count()
        }
        Some(Tag::Typedef) => tail.trim_end().ends_with('}'),
        _ => false,
    }
}
