use super::ast::{Assertion, Condition, GroupKind, Matcher, Node};
use super::class;
use super::cursor::{Cursor, Reference, is_word_character};
use super::error::Reason;
use super::groups::SlotTable;
use super::options::Options;

pub fn parse(pattern: &str, options: Options, slots: &SlotTable) -> Result<Node, Reason> {
    let mut parser = Parser {
        cursor: Cursor::new(pattern),
        options,
        slots,
        next_capture_number: 1,
        expects_condition: false,
        is_condition_test: false,
    };
    let node = parser.parse_alternation()?;

    match parser.cursor.peek() {
        None => Ok(node),
        Some(_) => Err(Reason::TooManyParens),
    }
}

enum GroupStart {
    Group(GroupKind),
    Conditional(Condition),
    Options,
}

struct Parser<'p, 's> {
    cursor: Cursor<'p>,
    options: Options,
    slots: &'s SlotTable,
    next_capture_number: u32,
    expects_condition: bool,
    is_condition_test: bool,
}

impl Parser<'_, '_> {
    fn parse_alternation(&mut self) -> Result<Node, Reason> {
        self.parse_branches().map(Node::alternation)
    }

    fn parse_branches(&mut self) -> Result<Vec<Node>, Reason> {
        let mut branches = vec![self.parse_branch()?];

        while self.cursor.consume('|') {
            branches.push(self.parse_branch()?);
        }

        Ok(branches)
    }

    fn parse_group_body(&mut self) -> Result<Vec<Node>, Reason> {
        let branches = self.parse_branches()?;

        if !self.cursor.consume(')') {
            return Err(Reason::NotEnoughParens);
        }

        Ok(branches)
    }

    fn parse_branch(&mut self) -> Result<Node, Reason> {
        let mut units = Vec::new();
        let mut follows_quantifier = false;

        loop {
            self.skip_trivia()?;

            let Some(character) = self.cursor.peek() else {
                break;
            };

            if matches!(character, '|' | ')') {
                break;
            }

            if self.cursor.starts_with_quantifier() {
                return Err(if follows_quantifier {
                    Reason::NestedQuantify(character)
                } else {
                    Reason::QuantifyAfterNothing
                });
            }

            self.cursor.advance();

            let Some(unit) = self.parse_unit(character)? else {
                follows_quantifier = false;
                continue;
            };
            let (unit, apply_quantifier) = self.apply_quantifier(unit)?;

            units.push(unit);
            follows_quantifier = apply_quantifier;
        }

        Ok(Node::concat(units))
    }

    fn skip_trivia(&mut self) -> Result<(), Reason> {
        self.cursor.skip_trivia(self.options.ignores_whitespace)
    }

    fn parse_unit(&mut self, character: char) -> Result<Option<Node>, Reason> {
        let is_multiline = self.options.is_multiline;

        Ok(Some(match character {
            '(' => return self.parse_group(),
            '[' => {
                let class = class::parse(&mut self.cursor)?;

                self.create_match_node(Matcher::Class(class))
            }
            '\\' => self.parse_backslash()?,
            '^' if is_multiline => Node::Assertion(Assertion::LineStart),
            '^' => Node::Assertion(Assertion::Start),
            '$' if is_multiline => Node::Assertion(Assertion::LineEnd),
            '$' => Node::Assertion(Assertion::EndOrFinalNewline),
            '.' => self.create_match_node(Matcher::Any {
                matches_newline: self.options.is_singleline,
            }),
            character => self.create_match_node(Matcher::Char(character)),
        }))
    }

    fn create_match_node(&self, matcher: Matcher) -> Node {
        Node::Match {
            matcher,
            ignores_case: self.options.ignores_case,
        }
    }

    fn apply_quantifier(&mut self, unit: Node) -> Result<(Node, bool), Reason> {
        self.skip_trivia()?;
        if !self.cursor.starts_with_quantifier() {
            return Ok((unit, false));
        }

        let (min, max) = match self.cursor.advance() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            _ => self.parse_bounds()?,
        };

        self.skip_trivia()?;

        let is_lazy = self.cursor.consume('?');

        if max.is_some_and(|max| min > max) {
            return Err(Reason::IllegalRange);
        }

        let node = Node::Repeat {
            node: Box::new(unit),
            min,
            max,
            is_lazy,
        };

        Ok((node, true))
    }

    fn parse_bounds(&mut self) -> Result<(u32, Option<u32>), Reason> {
        let min = self.cursor.parse_decimal()?;
        let max = if !self.cursor.consume(',') {
            Some(min)
        } else if self.cursor.peek() == Some('}') {
            None
        } else {
            Some(self.cursor.parse_decimal()?)
        };

        self.cursor.advance();

        Ok((min, max))
    }

    fn parse_group(&mut self) -> Result<Option<Node>, Reason> {
        let (outer_options, is_condition_test) = (self.options, self.is_condition_test);
        let node = match self.parse_group_start()? {
            GroupStart::Options => return Ok(None),
            GroupStart::Group(kind) => {
                self.is_condition_test = false;

                Node::Group {
                    kind,
                    body: Box::new(Node::alternation(self.parse_group_body()?)),
                }
            }
            GroupStart::Conditional(condition) => {
                self.is_condition_test = matches!(condition, Condition::Expression(_));

                let mut branches = self.parse_group_body()?.into_iter();
                let (Some(true_branch), false_branch, None) =
                    (branches.next(), branches.next(), branches.next())
                else {
                    return Err(Reason::TooManyAlternates);
                };

                Node::Conditional {
                    condition,
                    true_branch: Box::new(true_branch),
                    false_branch: false_branch.map(Box::new),
                }
            }
        };

        (self.options, self.is_condition_test) = (outer_options, is_condition_test);

        Ok(Some(node))
    }

    fn parse_group_start(&mut self) -> Result<GroupStart, Reason> {
        let condition = std::mem::take(&mut self.expects_condition);

        if self.cursor.peek() != Some('?') || self.cursor.remainder().starts_with("?)") {
            let kind = if self.options.is_explicit_capture || condition {
                GroupKind::NonCapture
            } else {
                let number = self.next_capture_number;

                self.next_capture_number += 1;

                GroupKind::Capture(number)
            };

            return Ok(GroupStart::Group(kind));
        }

        self.cursor.advance();

        let options_start = self.cursor.position();
        let kind = match self.cursor.advance() {
            Some(':') => GroupKind::NonCapture,
            Some('=') => GroupKind::Lookahead,
            Some('!') => GroupKind::NegativeLookahead,
            Some('>') => GroupKind::Atomic,
            Some(opening_delimiter @ ('<' | '\'')) => self.parse_named_group(opening_delimiter)?,
            Some('(') => return self.parse_condition().map(GroupStart::Conditional),
            Some(_) => {
                self.cursor.reset(options_start);

                return self.parse_inline_options();
            }
            None => return Err(Reason::UnrecognizedGroup),
        };

        Ok(GroupStart::Group(kind))
    }

    fn parse_inline_options(&mut self) -> Result<GroupStart, Reason> {
        if !self.is_condition_test {
            self.options.scan(&mut self.cursor);
        }

        match self.cursor.advance() {
            Some(')') => Ok(GroupStart::Options),
            Some(':') => Ok(GroupStart::Group(GroupKind::NonCapture)),
            _ => Err(Reason::UnrecognizedGroup),
        }
    }

    fn parse_named_group(&mut self, opening_delimiter: char) -> Result<GroupKind, Reason> {
        let closing_delimiter = if opening_delimiter == '<' { '>' } else { '\'' };

        match self.cursor.peek() {
            None => return Err(Reason::UnrecognizedGroup),
            Some('=' | '!') if opening_delimiter == '\'' => return Err(Reason::UnrecognizedGroup),
            Some('=') => {
                self.cursor.advance();

                return Ok(GroupKind::Lookbehind);
            }
            Some('!') => {
                self.cursor.advance();

                return Ok(GroupKind::NegativeLookbehind);
            }
            _ => {}
        }

        let has_leading_dash = self.cursor.peek() == Some('-');
        let number = match self.cursor.peek() {
            Some(character) if character.is_ascii_digit() => {
                let number = self.cursor.parse_decimal()?;

                self.expect_name_end(closing_delimiter, true)?;
                if number == 0 {
                    return Err(Reason::CapnumNotZero);
                }

                self.slots.contains(number).then_some(number)
            }
            Some(character) if is_word_character(character) => {
                let name = self.cursor.take_name();

                self.expect_name_end(closing_delimiter, true)?;

                self.slots.find_number(name)
            }
            Some('-') => None,
            _ => return Err(Reason::InvalidGroupName),
        };
        let is_balancing_group = (number.is_some() || has_leading_dash)
            && self.cursor.peek_nth(1).is_some()
            && self.cursor.consume('-');

        if is_balancing_group {
            self.parse_balancing_group(closing_delimiter)?;
        }

        let has_closing_delimiter = self.cursor.consume(closing_delimiter);

        match number {
            _ if has_closing_delimiter && is_balancing_group => Err(Reason::BalancingGroup),
            Some(number) if has_closing_delimiter => Ok(GroupKind::Capture(number)),
            _ => Err(Reason::UnrecognizedGroup),
        }
    }

    fn parse_balancing_group(&mut self, closing_delimiter: char) -> Result<u32, Reason> {
        let number = match self.cursor.peek() {
            Some(character) if character.is_ascii_digit() => {
                let number = self.cursor.parse_decimal()?;

                if !self.slots.contains(number) {
                    return Err(Reason::UndefinedBackref(number));
                }

                number
            }
            Some(character) if is_word_character(character) => {
                let name = self.cursor.take_name();

                self.slots
                    .find_number(name)
                    .ok_or_else(|| Reason::UndefinedNameRef(name.to_owned()))?
            }
            _ => return Err(Reason::InvalidGroupName),
        };

        self.expect_name_end(closing_delimiter, false)?;

        Ok(number)
    }

    fn expect_name_end(&self, closing_delimiter: char, allows_dash: bool) -> Result<(), Reason> {
        match self.cursor.peek() {
            Some(character)
                if character != closing_delimiter && !(allows_dash && character == '-') =>
            {
                Err(Reason::InvalidGroupName)
            }
            _ => Ok(()),
        }
    }

    fn parse_condition(&mut self) -> Result<Condition, Reason> {
        let open_paren_position = self.cursor.position() - 1;

        match self.cursor.peek() {
            Some(character) if character.is_ascii_digit() => {
                let number = self.cursor.parse_decimal()?;

                if !self.cursor.consume(')') {
                    return Err(Reason::MalformedReference(number));
                }

                if !self.slots.contains(number) {
                    return Err(Reason::UndefinedReference(number));
                }

                return Ok(Condition::Group(number));
            }
            Some(character) if is_word_character(character) => {
                let name = self.cursor.take_name();

                if let Some(number) = self.slots.find_number(name)
                    && self.cursor.consume(')')
                {
                    return Ok(Condition::Group(number));
                }
            }
            _ => {}
        }

        self.cursor.reset(open_paren_position);

        let mut group_characters = self.cursor.remainder().chars().skip(1);

        if group_characters.next() == Some('?') {
            match (group_characters.next(), group_characters.next()) {
                (Some('#'), _) => return Err(Reason::AlternationCantHaveComment),
                (Some('\''), _) => return Err(Reason::AlternationCantCapture),
                (Some('<'), Some(character)) if character != '!' && character != '=' => {
                    return Err(Reason::AlternationCantCapture);
                }
                _ => {}
            }
        }

        self.cursor.advance();
        self.expects_condition = true;
        self.is_condition_test = true;

        let group = self.parse_group()?.ok_or(Reason::UnrecognizedGroup)?;

        Ok(Condition::Expression(Box::new(group)))
    }

    fn parse_backslash(&mut self) -> Result<Node, Reason> {
        let character = self.cursor.peek().ok_or(Reason::IllegalEndEscape)?;

        if let Some(assertion) = to_escaped_assertion(character) {
            self.cursor.advance();

            return Ok(Node::Assertion(assertion));
        }

        if let Some(set) = class::parse_set_escape(&mut self.cursor)? {
            return Ok(self.create_match_node(Matcher::Set(set)));
        }

        let start_position = self.cursor.position();
        let slots = self.slots;
        let number = match self.cursor.parse_backreference()? {
            Some(Reference::Number(number) | Reference::BareNumber(number))
                if slots.contains(number) =>
            {
                Some(number)
            }
            Some(Reference::Number(number)) => return Err(Reason::UndefinedBackref(number)),
            Some(Reference::BareNumber(number)) if number <= 9 => {
                return Err(Reason::UndefinedBackref(number));
            }
            Some(Reference::Name(name)) => Some(
                slots
                    .find_number(name)
                    .ok_or_else(|| Reason::UndefinedNameRef(name.to_owned()))?,
            ),
            Some(Reference::BareNumber(_)) | None => None,
        };
        let matcher = match number {
            Some(number) => Matcher::Backreference(number),
            None => {
                self.cursor.reset(start_position);

                Matcher::Char(self.cursor.parse_character_escape()?)
            }
        };

        Ok(self.create_match_node(matcher))
    }
}

fn to_escaped_assertion(character: char) -> Option<Assertion> {
    Some(match character {
        'b' => Assertion::Boundary,
        'B' => Assertion::NonBoundary,
        'A' => Assertion::Start,
        'G' => Assertion::Continue,
        'Z' => Assertion::EndOrFinalNewline,
        'z' => Assertion::End,
        _ => return None,
    })
}
