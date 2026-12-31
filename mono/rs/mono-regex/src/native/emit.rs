use std::fmt::Write as _;

use super::ast::{Assertion, Class, ClassItem, Condition, GroupKind, Matcher, Node, Set, SetKind};
use super::cursor::WORD_CHARACTER_CLASSES;
use super::error::Reason;
use super::groups::GroupTable;

pub fn emit(node: &Node, groups: &GroupTable, ignores_case: bool) -> Result<String, Reason> {
    let mut emitter = Emitter {
        output: String::new(),
        groups,
        ignores_case,
    };

    if ignores_case {
        emitter.output.push_str("(?i)");
    }

    emitter.emit_node(node)?;

    Ok(emitter.output)
}

struct Emitter<'g> {
    output: String,
    groups: &'g GroupTable,
    ignores_case: bool,
}

impl Emitter<'_> {
    fn emit_node(&mut self, node: &Node) -> Result<(), Reason> {
        match node {
            Node::Match {
                matcher,
                ignores_case,
            } if *ignores_case != self.ignores_case => {
                self.output
                    .push_str(if *ignores_case { "(?i:" } else { "(?-i:" });
                self.emit_matcher(matcher)?;
                self.output.push(')');
            }
            Node::Match { matcher, .. } => self.emit_matcher(matcher)?,
            Node::Assertion(assertion) => self.output.push_str(to_assertion_syntax(*assertion)),
            Node::Group { kind, body } => {
                self.output.push_str(to_group_prefix(*kind));
                self.emit_node(body)?;
                self.output.push(')');
            }
            Node::Conditional {
                condition,
                true_branch,
                false_branch,
            } => {
                match condition {
                    Condition::Group(number) => {
                        let index = self
                            .groups
                            .find_index(*number)
                            .ok_or(Reason::UndefinedReference(*number))?;
                        let _ = write!(self.output, "(?({index})");
                    }
                    Condition::Expression(condition) => {
                        self.output.push_str("(?((?=");
                        self.emit_node(condition)?;
                        self.output.push_str("))");
                    }
                }

                self.emit_node(true_branch)?;
                if let Some(false_branch) = false_branch {
                    self.output.push('|');
                    self.emit_node(false_branch)?;
                }

                self.output.push(')');
            }
            Node::Repeat {
                node,
                min,
                max,
                is_lazy,
            } => {
                self.emit_node(node)?;

                let _ = match (min, max) {
                    (0, None) => write!(self.output, "*"),
                    (1, None) => write!(self.output, "+"),
                    (0, Some(1)) => write!(self.output, "?"),
                    (min, None) => write!(self.output, "{{{min},}}"),
                    (min, Some(max)) if min == max => write!(self.output, "{{{min}}}"),
                    (min, Some(max)) => write!(self.output, "{{{min},{max}}}"),
                };

                if *is_lazy {
                    self.output.push('?');
                }
            }
            Node::Concat(nodes) => {
                for node in nodes {
                    self.emit_node(node)?;
                }
            }
            Node::Alternation(branches) => {
                for (i, branch) in branches.iter().enumerate() {
                    if i > 0 {
                        self.output.push('|');
                    }

                    self.emit_node(branch)?;
                }
            }
        }

        Ok(())
    }

    fn emit_matcher(&mut self, matcher: &Matcher) -> Result<(), Reason> {
        match matcher {
            Matcher::Char(character) => push_char(&mut self.output, *character),
            Matcher::Any {
                matches_newline: true,
            } => self.output.push_str("(?s:.)"),
            Matcher::Any {
                matches_newline: false,
            } => self.output.push('.'),
            Matcher::Set(set) => push_set(&mut self.output, set, false),
            Matcher::Class(class) => push_class(&mut self.output, class),
            Matcher::Backreference(number) => {
                let index = self
                    .groups
                    .find_index(*number)
                    .ok_or(Reason::UndefinedBackref(*number))?;
                let _ = write!(self.output, r"\k<{index}>");
            }
        }

        Ok(())
    }
}

fn to_assertion_syntax(assertion: Assertion) -> &'static str {
    match assertion {
        Assertion::Start => r"\A",
        Assertion::LineStart => "(?m:^)",
        Assertion::End => r"\z",
        Assertion::EndOrFinalNewline => r"(?=\n?\z)",
        Assertion::LineEnd => "(?m:$)",
        Assertion::Boundary => r"\b",
        Assertion::NonBoundary => r"\B",
        Assertion::Continue => r"\G",
    }
}

fn to_group_prefix(kind: GroupKind) -> &'static str {
    match kind {
        GroupKind::Capture(_) => "(",
        GroupKind::NonCapture => "(?:",
        GroupKind::Lookahead => "(?=",
        GroupKind::NegativeLookahead => "(?!",
        GroupKind::Lookbehind => "(?<=",
        GroupKind::NegativeLookbehind => "(?<!",
        GroupKind::Atomic => "(?>",
    }
}

fn push_class(output: &mut String, class: &Class) {
    if class.subtraction.is_some() {
        output.push('[');
    }

    output.push('[');
    if class.negated {
        output.push('^');
    }

    for item in &class.items {
        match item {
            ClassItem::Char(character) => push_char(output, *character),
            ClassItem::Range(start, end) => {
                push_char(output, *start);
                output.push('-');
                push_char(output, *end);
            }
            ClassItem::Set(set) => push_set(output, set, true),
        }
    }

    output.push(']');
    if let Some(subtraction) = &class.subtraction {
        output.push_str("--");
        push_class(output, subtraction);
        output.push(']');
    }
}

fn push_set(output: &mut String, set: &Set, is_class_member: bool) {
    let to_escape_letter = |character: char| {
        if set.negated {
            character.to_ascii_uppercase()
        } else {
            character
        }
    };
    let _ = match &set.kind {
        SetKind::Digit => write!(output, r"\{}", to_escape_letter('d')),
        SetKind::Whitespace => write!(output, r"\{}", to_escape_letter('s')),
        SetKind::Property(name) => write!(output, r"\{}{{{name}}}", to_escape_letter('p')),
        SetKind::Word if is_class_member && !set.negated => {
            write!(output, "{WORD_CHARACTER_CLASSES}")
        }
        SetKind::Word if set.negated => write!(output, "[^{WORD_CHARACTER_CLASSES}]"),
        SetKind::Word => write!(output, "[{WORD_CHARACTER_CLASSES}]"),
    };
}

fn push_char(output: &mut String, character: char) {
    if "\\.+*?()|[]{}^$#&-~ ".contains(character) {
        output.push('\\');
        output.push(character);
    } else if character.is_control() {
        let _ = write!(output, r"\x{{{:X}}}", u32::from(character));
    } else {
        output.push(character);
    }
}
