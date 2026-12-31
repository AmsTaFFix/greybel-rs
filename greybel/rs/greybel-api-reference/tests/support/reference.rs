use super::reader::{Block, Link, Member, Section, Span, Token, TypePart, TypeText};

pub fn find_section<'a>(sections: &'a [Section], name: &str) -> &'a Section {
    sections
        .iter()
        .find(|section| section.name == name)
        .unwrap_or_else(|| panic!("the reference has no section {name}"))
}

pub fn find_member<'a>(section: &'a Section, name: &str) -> &'a Member {
    section
        .members
        .iter()
        .find(|member| member.name == name)
        .unwrap_or_else(|| panic!("{} has no member {name}", section.name))
}

pub fn collect_spans(blocks: &[Block]) -> Vec<&Span> {
    blocks
        .iter()
        .flat_map(|block| match block {
            Block::Paragraph { spans } | Block::Heading { spans, .. } => {
                spans.iter().collect::<Vec<_>>()
            }
            Block::List { items } => items.iter().flat_map(|item| &item.spans).collect(),
            Block::Code { .. } => Vec::new(),
            Block::Table { head, rows } => head
                .iter()
                .chain(rows.iter().flat_map(|row| &row.cells))
                .flat_map(|cell| &cell.spans)
                .collect(),
        })
        .collect()
}

pub fn format_text(blocks: &[Block]) -> String {
    blocks
        .iter()
        .flat_map(|block| match block {
            Block::Paragraph { spans } => vec![join(spans)],
            Block::List { items } => items
                .iter()
                .map(|item| format!("* {}", join(&item.spans)))
                .collect(),
            Block::Heading { level, spans } => {
                vec![format!(
                    "{} {}",
                    "#".repeat(usize::from(*level)),
                    join(spans)
                )]
            }
            Block::Code { tokens, .. } => vec![format_code(tokens)],
            Block::Table { head, rows } => std::iter::once(head)
                .chain(rows.iter().map(|row| &row.cells))
                .map(|cells| {
                    cells
                        .iter()
                        .map(|cell| join(&cell.spans))
                        .collect::<Vec<_>>()
                        .join(" | ")
                })
                .collect(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn join(spans: &[Span]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

pub fn collect_links(blocks: &[Block]) -> Vec<(String, Link)> {
    collect_spans(blocks)
        .into_iter()
        .filter_map(|span| Some((span.text.clone(), span.link.clone()?)))
        .collect()
}

pub fn format_code(tokens: &[Token]) -> String {
    tokens.iter().map(|token| token.text.as_str()).collect()
}

pub fn format_type_text(type_text: &TypeText) -> String {
    type_text
        .parts
        .iter()
        .map(|part| match part {
            TypePart::Text { text } => text.as_str(),
            TypePart::Name { name } => name.as_str(),
        })
        .collect()
}
