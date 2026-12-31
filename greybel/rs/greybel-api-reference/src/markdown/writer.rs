use std::fmt::Write as _;

use crate::protocol::{
    Argument, Block, Link, Member, MemberKind, Section, Span, Style, TableCell, Token, TypeText,
};

impl Section {
    #[must_use]
    pub fn to_markdown(&self, language: &str) -> String {
        MarkdownWriter::new(language).write_section(self)
    }

    /// The name code writes before a member: a library module's binding, such as `gfx`, or the section's name.
    #[must_use]
    pub fn member_owner(&self) -> &str {
        self.binding.as_deref().unwrap_or(&self.name)
    }
}

impl Member {
    #[must_use]
    pub fn signature(&self) -> String {
        match &self.kind {
            MemberKind::Function {
                arguments, returns, ..
            } => {
                let arguments = arguments
                    .iter()
                    .map(Argument::to_text)
                    .collect::<Vec<_>>()
                    .join(", ");

                format!(
                    "{}({arguments}): {}",
                    self.name,
                    TypeText::format_union(returns)
                )
            }
            MemberKind::Value { r#type } => format!("{}: {}", self.name, r#type.to_text()),
        }
    }

    #[must_use]
    pub fn to_markdown(&self, owner: &str, language: &str) -> String {
        MarkdownWriter::new(language).write_member(owner, self)
    }
}

impl Argument {
    fn to_text(&self) -> String {
        let mut text = self.name.clone();

        if self.optional && self.default.is_none() {
            text.push('?');
        }

        if !self.types.is_empty() {
            let _ = write!(text, ": {}", TypeText::format_union(&self.types));
        }

        if let Some(default) = &self.default {
            let _ = write!(text, " = {}", default.to_text());
        }

        text
    }
}

struct MarkdownWriter<'a> {
    text: String,
    language: &'a str,
}

impl<'a> MarkdownWriter<'a> {
    const fn new(language: &'a str) -> Self {
        Self {
            text: String::new(),
            language,
        }
    }

    fn write_section(mut self, section: &Section) -> String {
        let _ = writeln!(self.text, "# {}", section.name);

        if let Some(extends) = &section.extends {
            let _ = writeln!(self.text, "\nExtends `{extends}`.");
        }

        if let Some(alias) = &section.alias {
            let _ = writeln!(self.text, "\n`type {} = {}`", section.name, alias.to_text());
        }

        if !section.exports.is_empty() {
            let _ = writeln!(
                self.text,
                "\nExports `{}`.",
                TypeText::format_union(&section.exports)
            );
        }

        self.write_description(&section.description, &section.example);

        for member in &section.members {
            self.text.push('\n');
            self.text
                .push_str(&member.to_markdown(section.member_owner(), self.language));
        }

        self.text
    }

    fn write_member(mut self, owner: &str, member: &Member) -> String {
        let _ = writeln!(self.text, "## `{owner}.{}`", member.signature());

        if let MemberKind::Function {
            return_variations, ..
        } = &member.kind
            && !return_variations.is_empty()
        {
            let variations = return_variations
                .iter()
                .map(|literal| format!("`{}`", literal.to_text()))
                .collect::<Vec<_>>()
                .join(", ");

            let _ = writeln!(self.text, "\nKnown return values: {variations}.");
        }

        if !member.tags.is_empty() {
            let _ = writeln!(self.text, "\nTags: {}.", member.tags.join(", "));
        }

        self.write_description(&member.description, &member.example);

        self.text
    }

    fn write_description(&mut self, description: &[Block], example: &[Token]) {
        for block in description {
            self.text.push('\n');
            self.write_block(block);
        }

        if !example.is_empty() {
            let _ = writeln!(
                self.text,
                "\n```{}\n{}\n```",
                self.language,
                Self::format_code(example)
            );
        }
    }

    fn write_block(&mut self, block: &Block) {
        match block {
            Block::Paragraph { spans } => {
                let _ = writeln!(self.text, "{}", Self::format_spans(spans));
            }
            Block::List { items } => {
                for item in items {
                    let _ = writeln!(self.text, "- {}", Self::format_spans(&item.spans));
                }
            }
            Block::Heading { level, spans } => {
                let marks = "#".repeat(usize::from(*level));

                let _ = writeln!(self.text, "{marks} {}", Self::format_spans(spans));
            }
            Block::Table { head, rows } => {
                let _ = writeln!(self.text, "{}", Self::format_table_row(head));
                let _ = writeln!(self.text, "|{}", " --- |".repeat(head.len()));

                for row in rows {
                    let _ = writeln!(self.text, "{}", Self::format_table_row(&row.cells));
                }
            }
            Block::Code { tokens, language } => {
                let fence = language.as_deref().unwrap_or(self.language);

                let _ = writeln!(self.text, "```{fence}\n{}\n```", Self::format_code(tokens));
            }
        }
    }

    fn format_table_row(cells: &[TableCell]) -> String {
        cells.iter().fold("|".to_owned(), |mut text, cell| {
            let _ = write!(
                text,
                " {} |",
                Self::format_spans(&cell.spans).replace('|', "\\|")
            );

            text
        })
    }

    fn format_code(tokens: &[Token]) -> String {
        let code: String = tokens.iter().map(|token| token.text.as_str()).collect();

        code.trim_end().to_owned()
    }

    fn format_spans(spans: &[Span]) -> String {
        spans.iter().map(Self::format_span).collect()
    }

    fn format_span(span: &Span) -> String {
        let text = match span.style {
            Style::Plain => span.text.clone(),
            Style::Emphasis => format!("*{}*", span.text),
            Style::Strong => format!("**{}**", span.text),
            Style::Code => format!("`{}`", span.text),
        };

        match &span.link {
            Some(Link::Web { url }) => format!("[{text}]({url})"),
            Some(Link::Type { .. } | Link::Member { .. } | Link::Page { .. }) | None => text,
        }
    }
}
