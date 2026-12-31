use bitflags::bitflags;

use crate::buffer::{MAX_DIGITS, NumberBuffer};
use crate::info::{INVARIANT_INFO, NumberFormatInfo};

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct NumberStyles: u32 {
        const ALLOW_LEADING_WHITE = 0x001;
        const ALLOW_TRAILING_WHITE = 0x002;
        const ALLOW_LEADING_SIGN = 0x004;
        const ALLOW_TRAILING_SIGN = 0x008;
        const ALLOW_PARENTHESES = 0x010;
        const ALLOW_DECIMAL_POINT = 0x020;
        const ALLOW_THOUSANDS = 0x040;
        const ALLOW_EXPONENT = 0x080;
        const ALLOW_CURRENCY_SYMBOL = 0x100;
        const ALLOW_HEX_SPECIFIER = 0x200;

        const INTEGER = Self::ALLOW_LEADING_WHITE.bits()
            | Self::ALLOW_TRAILING_WHITE.bits()
            | Self::ALLOW_LEADING_SIGN.bits();
        const HEX_NUMBER = Self::ALLOW_LEADING_WHITE.bits()
            | Self::ALLOW_TRAILING_WHITE.bits()
            | Self::ALLOW_HEX_SPECIFIER.bits();
        const NUMBER = Self::INTEGER.bits()
            | Self::ALLOW_TRAILING_SIGN.bits()
            | Self::ALLOW_DECIMAL_POINT.bits()
            | Self::ALLOW_THOUSANDS.bits();
        const FLOAT = Self::INTEGER.bits()
            | Self::ALLOW_DECIMAL_POINT.bits()
            | Self::ALLOW_EXPONENT.bits();
        const CURRENCY = Self::NUMBER.bits()
            | Self::ALLOW_PARENTHESES.bits()
            | Self::ALLOW_CURRENCY_SYMBOL.bits();
        const ANY = Self::CURRENCY.bits() | Self::ALLOW_EXPONENT.bits();
    }
}

const STATE_SIGN: u32 = 0x01;
const STATE_PARENS: u32 = 0x02;
const STATE_DIGITS: u32 = 0x04;
const STATE_NON_ZERO: u32 = 0x08;
const STATE_DECIMAL: u32 = 0x10;
const STATE_CURRENCY: u32 = 0x20;

const MAX_EXPONENT: i32 = 1000;
const OVERFLOWED_EXPONENT: i32 = 9999;
const INT32_PRECISION: i32 = 10;

#[must_use]
pub fn parse_f64(text: &str, styles: NumberStyles) -> Option<f64> {
    assert!(
        !styles.contains(NumberStyles::ALLOW_HEX_SPECIFIER),
        "AllowHexSpecifier is not supported on floating point data types"
    );

    let info = &INVARIANT_INFO;

    if let Some(number) = string_to_number(text, styles, info, false) {
        return number_buffer_to_f64(&number);
    }

    let trimmed_text = text.trim();

    if trimmed_text == info.positive_infinity_symbol {
        Some(f64::INFINITY)
    } else if trimmed_text == info.negative_infinity_symbol {
        Some(f64::NEG_INFINITY)
    } else if trimmed_text == info.nan_symbol {
        Some(f64::NAN)
    } else {
        None
    }
}

#[must_use]
pub fn parse_i32(text: &str, styles: NumberStyles) -> Option<i32> {
    let info = &INVARIANT_INFO;

    if NumberStyles::INTEGER.contains(styles) {
        return parse_i32_integer_style(text.as_bytes(), styles);
    }

    if styles.contains(NumberStyles::ALLOW_HEX_SPECIFIER) {
        assert!(
            NumberStyles::HEX_NUMBER.contains(styles),
            "AllowHexSpecifier combines only with HexNumber's flags"
        );

        return parse_u32_hex_style(text.as_bytes(), styles).map(|value| value as i32);
    }

    string_to_number(text, styles, info, false).and_then(|number| number_to_i32(&number))
}

fn number_buffer_to_f64(number: &NumberBuffer) -> Option<f64> {
    let value = number.to_f64();

    if !value.is_finite() {
        return None;
    }

    Some(if value == 0.0 { 0.0 } else { value })
}

fn string_to_number(
    text: &str,
    styles: NumberStyles,
    info: &NumberFormatInfo,
    parse_decimal: bool,
) -> Option<NumberBuffer> {
    let (number, end) = parse_number(text, styles, info, parse_decimal)?;

    if end < text.len() && !is_nul_padding(&text.as_bytes()[end..]) {
        return None;
    }

    Some(number)
}

fn is_nul_padding(remainder: &[u8]) -> bool {
    remainder.iter().all(|&byte| byte == 0)
}

fn is_white(character: char) -> bool {
    matches!(character, ' ' | '\t'..='\r')
}

fn char_at(text: &str, index: usize) -> char {
    text.get(index..)
        .and_then(|remainder| remainder.chars().next())
        .unwrap_or('\0')
}

fn match_chars(text: &str, mut index: usize, value: &str) -> Option<usize> {
    if value.is_empty() {
        return None;
    }

    for expected_character in value.chars() {
        let actual_character = char_at(text, index);

        if actual_character != expected_character
            && !(expected_character == '\u{a0}' && actual_character == ' ')
        {
            return None;
        }

        index += actual_character.len_utf8();
    }

    Some(index)
}

#[allow(clippy::too_many_lines)]
fn parse_number(
    text: &str,
    styles: NumberStyles,
    info: &NumberFormatInfo,
    parse_decimal: bool,
) -> Option<(NumberBuffer, usize)> {
    let mut number = NumberBuffer::new();
    let allows_currency_symbol = styles.contains(NumberStyles::ALLOW_CURRENCY_SYMBOL);
    let (decimal_separator, group_separator) = if allows_currency_symbol {
        (
            info.currency_decimal_separator,
            info.currency_group_separator,
        )
    } else {
        (info.number_decimal_separator, info.number_group_separator)
    };
    let mut currency_symbol = allows_currency_symbol.then_some(info.currency_symbol);

    let mut state = 0;
    let mut index = 0;
    let mut character = char_at(text, index);
    let match_sign = |number: &mut NumberBuffer, index: usize| {
        match_chars(text, index, info.positive_sign).or_else(|| {
            let next_index = match_chars(text, index, info.negative_sign);

            if next_index.is_some() {
                number.sign = true;
            }

            next_index
        })
    };

    loop {
        let is_significant_character = !is_white(character)
            || !styles.contains(NumberStyles::ALLOW_LEADING_WHITE)
            || (state & STATE_SIGN != 0
                && state & STATE_CURRENCY == 0
                && info.number_negative_pattern != 2);

        if is_significant_character {
            let next_index = if styles.contains(NumberStyles::ALLOW_LEADING_SIGN)
                && state & STATE_SIGN == 0
                && let Some(next_index) = match_sign(&mut number, index)
            {
                state |= STATE_SIGN;

                next_index
            } else if character == '('
                && styles.contains(NumberStyles::ALLOW_PARENTHESES)
                && state & STATE_SIGN == 0
            {
                state |= STATE_SIGN | STATE_PARENS;
                number.sign = true;

                index + 1
            } else if let Some(symbol) = currency_symbol
                && let Some(next_index) = match_chars(text, index, symbol)
            {
                state |= STATE_CURRENCY;
                currency_symbol = None;

                next_index
            } else {
                break;
            };

            index = next_index;
        } else {
            index += character.len_utf8();
        }

        character = char_at(text, index);
    }

    let mut digit_count = 0;
    let mut digit_end = 0;

    loop {
        if character.is_ascii_digit() {
            state |= STATE_DIGITS;
            if character != '0' || state & STATE_NON_ZERO != 0 {
                if digit_count < MAX_DIGITS {
                    number.set_digit(digit_count, character as u8);
                    digit_count += 1;
                    if character != '0' || parse_decimal {
                        digit_end = digit_count;
                    }
                }

                if state & STATE_DECIMAL == 0 {
                    number.scale += 1;
                }

                state |= STATE_NON_ZERO;
            } else if state & STATE_DECIMAL != 0 {
                number.scale -= 1;
            }

            index += 1;
        } else if styles.contains(NumberStyles::ALLOW_DECIMAL_POINT)
            && state & STATE_DECIMAL == 0
            && let Some(next_index) = match_chars(text, index, decimal_separator).or_else(|| {
                (allows_currency_symbol && state & STATE_CURRENCY == 0)
                    .then(|| match_chars(text, index, info.number_decimal_separator))
                    .flatten()
            })
        {
            state |= STATE_DECIMAL;
            index = next_index;
        } else if styles.contains(NumberStyles::ALLOW_THOUSANDS)
            && state & STATE_DIGITS != 0
            && state & STATE_DECIMAL == 0
            && let Some(next_index) = match_chars(text, index, group_separator).or_else(|| {
                (allows_currency_symbol && state & STATE_CURRENCY == 0)
                    .then(|| match_chars(text, index, info.number_group_separator))
                    .flatten()
            })
        {
            index = next_index;
        } else {
            break;
        }

        character = char_at(text, index);
    }

    number.precision = i32::try_from(digit_end).expect("at most 50 digits");
    number.set_digit(digit_end, 0);
    if state & STATE_DIGITS == 0 {
        return None;
    }

    if matches!(character, 'E' | 'e') && styles.contains(NumberStyles::ALLOW_EXPONENT) {
        let exponent_start = index;

        index += 1;

        let mut is_negative = false;

        if let Some(next_index) = match_chars(text, index, info.positive_sign) {
            index = next_index;
        } else if let Some(next_index) = match_chars(text, index, info.negative_sign) {
            index = next_index;
            is_negative = true;
        }

        character = char_at(text, index);

        if character.is_ascii_digit() {
            let mut exponent: i32 = 0;

            loop {
                exponent = exponent * 10 + (character as i32 - '0' as i32);
                index += 1;
                character = char_at(text, index);
                if exponent > MAX_EXPONENT {
                    exponent = OVERFLOWED_EXPONENT;
                    while character.is_ascii_digit() {
                        index += 1;
                        character = char_at(text, index);
                    }
                }

                if !character.is_ascii_digit() {
                    break;
                }
            }

            number.scale += if is_negative { -exponent } else { exponent };
        } else {
            index = exponent_start;
            character = char_at(text, index);
        }
    }

    loop {
        if !is_white(character) || !styles.contains(NumberStyles::ALLOW_TRAILING_WHITE) {
            let next_index = if styles.contains(NumberStyles::ALLOW_TRAILING_SIGN)
                && state & STATE_SIGN == 0
                && let Some(next_index) = match_sign(&mut number, index)
            {
                state |= STATE_SIGN;

                next_index
            } else if character == ')' && state & STATE_PARENS != 0 {
                state &= !STATE_PARENS;

                index + 1
            } else if let Some(symbol) = currency_symbol
                && let Some(next_index) = match_chars(text, index, symbol)
            {
                currency_symbol = None;

                next_index
            } else {
                break;
            };

            index = next_index;
        } else {
            index += character.len_utf8();
        }

        character = char_at(text, index);
    }

    if state & STATE_PARENS != 0 {
        return None;
    }

    if state & STATE_NON_ZERO == 0 {
        if !parse_decimal {
            number.scale = 0;
        }

        if state & STATE_DECIMAL == 0 {
            number.sign = false;
        }
    }

    Some((number, index))
}

fn number_to_i32(number: &NumberBuffer) -> Option<i32> {
    let mut remaining_scale = number.scale;

    if remaining_scale > INT32_PRECISION || remaining_scale < number.precision {
        return None;
    }

    let mut value: i32 = 0;
    let mut cursor = 0;

    while remaining_scale > 0 {
        remaining_scale -= 1;
        if value as u32 > i32::MAX as u32 / 10 {
            return None;
        }

        value = value.wrapping_mul(10);

        let digit = number.digit(cursor);

        if digit != 0 {
            value = value.wrapping_add(i32::from(digit - b'0'));
            cursor += 1;
        }
    }

    if number.sign {
        value = value.wrapping_neg();

        (value <= 0).then_some(value)
    } else {
        (value >= 0).then_some(value)
    }
}

fn is_white_byte(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t'..=b'\r')
}

enum DigitScan {
    End {
        value: u32,
        overflow: bool,
    },
    TrailingBytes {
        value: u32,
        overflow: bool,
        index: usize,
    },
}

fn finish_digits(text: &[u8], styles: NumberStyles, digits: DigitScan) -> Option<u32> {
    let (value, overflow) = match digits {
        DigitScan::End { value, overflow } => (value, overflow),
        DigitScan::TrailingBytes {
            value,
            overflow,
            mut index,
        } => {
            if is_white_byte(text[index]) {
                if !styles.contains(NumberStyles::ALLOW_TRAILING_WHITE) {
                    return None;
                }

                index += 1;
                while index < text.len() && is_white_byte(text[index]) {
                    index += 1;
                }
            }

            if !is_nul_padding(&text[index..]) {
                return None;
            }

            (value, overflow)
        }
    };

    (!overflow).then_some(value)
}

fn parse_i32_integer_style(text: &[u8], styles: NumberStyles) -> Option<i32> {
    let mut index = 0;
    let mut current_byte = *text.first()?;
    let advance = |index: &mut usize| -> Option<u8> {
        *index += 1;

        text.get(*index).copied()
    };

    if styles.contains(NumberStyles::ALLOW_LEADING_WHITE) && is_white_byte(current_byte) {
        loop {
            current_byte = advance(&mut index)?;
            if !is_white_byte(current_byte) {
                break;
            }
        }
    }

    let mut is_negative = false;

    if styles.contains(NumberStyles::ALLOW_LEADING_SIGN) {
        if current_byte == b'-' {
            is_negative = true;
            current_byte = advance(&mut index)?;
        } else if current_byte == b'+' {
            current_byte = advance(&mut index)?;
        }
    }

    if !current_byte.is_ascii_digit() {
        return None;
    }

    let digits = 'digits: {
        let mut value: u32 = 0;
        let mut overflow = false;

        if current_byte == b'0' {
            loop {
                let Some(next_byte) = advance(&mut index) else {
                    break 'digits DigitScan::End { value, overflow };
                };

                current_byte = next_byte;
                if current_byte != b'0' {
                    break;
                }
            }

            if !current_byte.is_ascii_digit() {
                break 'digits DigitScan::TrailingBytes {
                    value,
                    overflow,
                    index,
                };
            }
        }

        value = u32::from(current_byte - b'0');
        for _ in 0..8 {
            let Some(next_byte) = advance(&mut index) else {
                break 'digits DigitScan::End { value, overflow };
            };

            current_byte = next_byte;
            if !current_byte.is_ascii_digit() {
                break 'digits DigitScan::TrailingBytes {
                    value,
                    overflow,
                    index,
                };
            }

            value = 10 * value + u32::from(current_byte - b'0');
        }

        let Some(next_byte) = advance(&mut index) else {
            break 'digits DigitScan::End { value, overflow };
        };

        current_byte = next_byte;
        if !current_byte.is_ascii_digit() {
            break 'digits DigitScan::TrailingBytes {
                value,
                overflow,
                index,
            };
        }

        if value > i32::MAX as u32 / 10 {
            overflow = true;
        }

        value = value
            .wrapping_mul(10)
            .wrapping_add(u32::from(current_byte - b'0'));
        if value > i32::MAX as u32 + u32::from(is_negative) {
            overflow = true;
        }

        loop {
            let Some(next_byte) = advance(&mut index) else {
                break 'digits DigitScan::End { value, overflow };
            };

            current_byte = next_byte;
            if !current_byte.is_ascii_digit() {
                break 'digits DigitScan::TrailingBytes {
                    value,
                    overflow,
                    index,
                };
            }

            overflow = true;
        }
    };
    let value = finish_digits(text, styles, digits)? as i32;

    Some(if is_negative {
        value.wrapping_neg()
    } else {
        value
    })
}

fn parse_u32_hex_style(text: &[u8], styles: NumberStyles) -> Option<u32> {
    let parse_hex_digit = |byte: u8| char::from(byte).to_digit(16);
    let mut index = 0;
    let mut current_byte = *text.first()?;
    let advance = |index: &mut usize| -> Option<u8> {
        *index += 1;

        text.get(*index).copied()
    };

    if styles.contains(NumberStyles::ALLOW_LEADING_WHITE) && is_white_byte(current_byte) {
        loop {
            current_byte = advance(&mut index)?;
            if !is_white_byte(current_byte) {
                break;
            }
        }
    }

    let mut value = parse_hex_digit(current_byte)?;
    let digits = 'digits: {
        let overflow = false;

        if current_byte == b'0' {
            loop {
                let Some(next_byte) = advance(&mut index) else {
                    break 'digits DigitScan::End { value: 0, overflow };
                };

                current_byte = next_byte;
                if current_byte != b'0' {
                    break;
                }
            }

            match parse_hex_digit(current_byte) {
                Some(digit) => value = digit,
                None => {
                    break 'digits DigitScan::TrailingBytes {
                        value: 0,
                        overflow,
                        index,
                    };
                }
            }
        }

        for _ in 0..7 {
            let Some(next_byte) = advance(&mut index) else {
                break 'digits DigitScan::End { value, overflow };
            };

            current_byte = next_byte;

            let Some(digit) = parse_hex_digit(current_byte) else {
                break 'digits DigitScan::TrailingBytes {
                    value,
                    overflow,
                    index,
                };
            };

            value = 16 * value + digit;
        }

        let Some(next_byte) = advance(&mut index) else {
            break 'digits DigitScan::End { value, overflow };
        };

        current_byte = next_byte;
        if parse_hex_digit(current_byte).is_none() {
            break 'digits DigitScan::TrailingBytes {
                value,
                overflow,
                index,
            };
        }

        loop {
            let Some(next_byte) = advance(&mut index) else {
                break 'digits DigitScan::End {
                    value,
                    overflow: true,
                };
            };

            current_byte = next_byte;
            if parse_hex_digit(current_byte).is_none() {
                break 'digits DigitScan::TrailingBytes {
                    value,
                    overflow: true,
                    index,
                };
            }
        }
    };

    finish_digits(text, styles, digits)
}
