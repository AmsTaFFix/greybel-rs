use super::ast::{Class, ClassItem, Set, SetKind};
use super::cursor::Cursor;
use super::error::Reason;

pub fn parse(cursor: &mut Cursor<'_>) -> Result<Class, Reason> {
    scan(cursor, true)
}

pub fn skip(cursor: &mut Cursor<'_>) -> Result<(), Reason> {
    scan(cursor, false).map(drop)
}

pub fn parse_set_escape(cursor: &mut Cursor<'_>) -> Result<Option<Set>, Reason> {
    let Some(escape_letter) = cursor.peek().filter(|&character| is_set_escape(character)) else {
        return Ok(None);
    };

    cursor.advance();

    let kind = match escape_letter.to_ascii_lowercase() {
        'd' => SetKind::Digit,
        's' => SetKind::Whitespace,
        'w' => SetKind::Word,
        _ => SetKind::Property(cursor.parse_property_name()?.to_owned()),
    };

    Ok(Some(Set {
        kind,
        negated: escape_letter.is_ascii_uppercase(),
    }))
}

fn is_set_escape(character: char) -> bool {
    matches!(character, 'd' | 'D' | 's' | 'S' | 'w' | 'W' | 'p' | 'P')
}

enum Member {
    Set(Set),
    Dash,
    Char { character: char, is_escaped: bool },
}

fn scan(cursor: &mut Cursor<'_>, builds_class: bool) -> Result<Class, Reason> {
    let mut class = Class {
        negated: cursor.consume('^'),
        items: Vec::new(),
        subtraction: None,
    };
    let mut range_start = None;
    let mut is_class_start = true;

    loop {
        let is_first_member = std::mem::replace(&mut is_class_start, false);
        let character = cursor.advance().ok_or(Reason::UnterminatedBracket)?;

        if character == ']' && !is_first_member {
            return Ok(class);
        }

        let (character, is_escaped) =
            match parse_member(cursor, character, range_start.is_some(), builds_class)? {
                Member::Set(set) => {
                    class.items.push(ClassItem::Set(set));
                    continue;
                }
                Member::Dash => {
                    class.items.push(ClassItem::Char('-'));
                    continue;
                }
                Member::Char {
                    character,
                    is_escaped,
                } => (character, is_escaped),
            };

        if let Some(start) = range_start.take() {
            if !builds_class {
                continue;
            }

            if character == '[' && !is_escaped {
                class.items.push(ClassItem::Char(start));
                class.subtraction = Some(parse_subtraction(cursor)?);
            } else if start > character {
                return Err(Reason::ReversedCharRange);
            } else {
                class.items.push(ClassItem::Range(start, character));
            }
        } else if cursor.peek() == Some('-')
            && cursor.peek_nth(1).is_some_and(|character| character != ']')
        {
            range_start = Some(character);
            cursor.advance();
        } else if character == '-' && !is_escaped && !is_first_member && cursor.peek() == Some('[')
        {
            cursor.advance();

            if builds_class {
                class.subtraction = Some(parse_subtraction(cursor)?);
            } else {
                skip(cursor)?;
            }
        } else {
            class.items.push(ClassItem::Char(character));
        }
    }
}

fn parse_member(
    cursor: &mut Cursor<'_>,
    character: char,
    is_range_end: bool,
    builds_class: bool,
) -> Result<Member, Reason> {
    match character {
        '\\' if cursor.peek().is_some() => {
            let rejects_set_escapes = builds_class && is_range_end;

            if let Some(escape_letter) = cursor
                .peek()
                .filter(|&character| rejects_set_escapes && is_set_escape(character))
            {
                return Err(Reason::BadClassInCharRange(escape_letter));
            }

            if let Some(set) = parse_set_escape(cursor)? {
                return Ok(Member::Set(set));
            }

            if cursor.consume('-') {
                return Ok(Member::Dash);
            }

            let character = cursor.parse_character_escape()?;

            Ok(Member::Char {
                character,
                is_escaped: true,
            })
        }
        '[' if !is_range_end && cursor.peek() == Some(':') => {
            let start_position = cursor.position();

            cursor.advance();
            cursor.take_name();
            if !(cursor.consume(':') && cursor.consume(']')) {
                cursor.reset(start_position);
            }

            Ok(Member::Char {
                character,
                is_escaped: false,
            })
        }
        character => Ok(Member::Char {
            character,
            is_escaped: false,
        }),
    }
}

fn parse_subtraction(cursor: &mut Cursor<'_>) -> Result<Box<Class>, Reason> {
    let class = parse(cursor)?;

    if cursor.peek().is_some_and(|character| character != ']') {
        return Err(Reason::SubtractionMustBeLast);
    }

    Ok(Box::new(class))
}
