use std::fmt::Write;

use thiserror::Error;

use crate::buffer::NumberBuffer;
use crate::info::{INVARIANT_INFO, NumberFormatInfo};

const FLOAT_PRECISION: i32 = 7;
const DOUBLE_PRECISION: i32 = 15;
const FLOAT_ROUND_TRIP_PRECISION: i32 = 9;
const DOUBLE_ROUND_TRIP_PRECISION: i32 = 17;

const POSITIVE_NUMBER_FORMAT: &str = "#";
const NEGATIVE_NUMBER_FORMATS: [&str; 5] = ["(#)", "-#", "- #", "#-", "# -"];
const POSITIVE_CURRENCY_FORMATS: [&str; 4] = ["$#", "#$", "$ #", "# $"];
const NEGATIVE_CURRENCY_FORMATS: [&str; 16] = [
    "($#)", "-$#", "$-#", "$#-", "(#$)", "-#$", "#-$", "#$-", "-# $", "-$ #", "# $-", "$ #-",
    "$ -#", "#- $", "($ #)", "(# $)",
];
const POSITIVE_PERCENT_FORMATS: [&str; 4] = ["# %", "#%", "%#", "% #"];
const NEGATIVE_PERCENT_FORMATS: [&str; 12] = [
    "-# %", "-#%", "-%#", "%-#", "%#-", "#-%", "#%-", "-% #", "# %-", "% #-", "% -#", "#- %",
];

const NO_DIGIT: i32 = 0x7FFF_FFFF;
const MAX_EXPONENT_DIGITS: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("Format specifier was invalid.")]
pub struct FormatError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Format {
    specifier: char,
    digits: i32,
    custom: Box<[char]>,
}

impl Format {
    #[must_use]
    pub fn new(format: &str) -> Self {
        let chars: Vec<char> = format.chars().collect();
        let (specifier, digits) = parse_specifier(&chars);
        let custom = if specifier == '\0' {
            chars.into_boxed_slice()
        } else {
            Box::default()
        };

        Self {
            specifier,
            digits,
            custom,
        }
    }

    pub fn format_f64(&self, value: f64) -> Result<String, FormatError> {
        let mut output = String::new();

        self.write_f64(&mut output, value)?;

        Ok(output)
    }

    pub fn format_f32(&self, value: f32) -> Result<String, FormatError> {
        let mut output = String::new();

        self.write_f32(&mut output, value)?;

        Ok(output)
    }

    pub fn write_f64(&self, output: &mut String, value: f64) -> Result<(), FormatError> {
        let info = &INVARIANT_INFO;
        let mut precision = DOUBLE_PRECISION;

        match self.specifier {
            'R' | 'r' => {
                let mut number = NumberBuffer::from_f64(value, DOUBLE_PRECISION);

                if let Some(symbol) = find_special_symbol(&number, info) {
                    output.push_str(symbol);
                } else if number.to_f64() == value {
                    number_to_string(output, &mut number, 'G', DOUBLE_PRECISION, info)?;
                } else {
                    let mut number = NumberBuffer::from_f64(value, DOUBLE_ROUND_TRIP_PRECISION);

                    number_to_string(output, &mut number, 'G', DOUBLE_ROUND_TRIP_PRECISION, info)?;
                }

                return Ok(());
            }
            'E' | 'e' if self.digits > 14 => precision = DOUBLE_ROUND_TRIP_PRECISION,
            'G' | 'g' if self.digits > 15 => precision = DOUBLE_ROUND_TRIP_PRECISION,
            _ => {}
        }

        let mut number = NumberBuffer::from_f64(value, precision);

        self.write(output, &mut number, info)
    }

    pub fn write_f32(&self, output: &mut String, value: f32) -> Result<(), FormatError> {
        let info = &INVARIANT_INFO;
        let mut precision = FLOAT_PRECISION;

        match self.specifier {
            'R' | 'r' => {
                let mut number = NumberBuffer::from_f64(f64::from(value), FLOAT_PRECISION);

                if let Some(symbol) = find_special_symbol(&number, info) {
                    output.push_str(symbol);
                } else if number.to_f64() as f32 == value {
                    number_to_string(output, &mut number, 'G', FLOAT_PRECISION, info)?;
                } else {
                    let mut number =
                        NumberBuffer::from_f64(f64::from(value), FLOAT_ROUND_TRIP_PRECISION);

                    number_to_string(output, &mut number, 'G', FLOAT_ROUND_TRIP_PRECISION, info)?;
                }

                return Ok(());
            }
            'E' | 'e' if self.digits > 6 => precision = FLOAT_ROUND_TRIP_PRECISION,
            'G' | 'g' if self.digits > 7 => precision = FLOAT_ROUND_TRIP_PRECISION,
            _ => {}
        }

        let mut number = NumberBuffer::from_f64(f64::from(value), precision);

        self.write(output, &mut number, info)
    }

    fn write(
        &self,
        output: &mut String,
        number: &mut NumberBuffer,
        info: &NumberFormatInfo,
    ) -> Result<(), FormatError> {
        if let Some(symbol) = find_special_symbol(number, info) {
            output.push_str(symbol);
        } else if self.specifier == '\0' {
            number_to_string_format(output, number, &self.custom, info);
        } else {
            number_to_string(output, number, self.specifier, self.digits, info)?;
        }

        Ok(())
    }
}

pub fn format_f64(value: f64, format: &str) -> Result<String, FormatError> {
    Format::new(format).format_f64(value)
}

pub fn format_f32(value: f32, format: &str) -> Result<String, FormatError> {
    Format::new(format).format_f32(value)
}

fn find_special_symbol(number: &NumberBuffer, info: &NumberFormatInfo) -> Option<&'static str> {
    if number.is_nan() {
        Some(info.nan_symbol)
    } else if number.is_infinity() {
        Some(if number.sign {
            info.negative_infinity_symbol
        } else {
            info.positive_infinity_symbol
        })
    } else {
        None
    }
}

fn parse_specifier(format: &[char]) -> (char, i32) {
    if let Some(&specifier) = format.first()
        && specifier.is_ascii_alphabetic()
    {
        let read_digit = |index: usize| format[index].to_digit(10).map(|digit| digit as i32);

        match format.len() {
            1 => return (specifier, -1),
            2 => {
                if let Some(digit) = read_digit(1) {
                    return (specifier, digit);
                }
            }
            3 => {
                if let (Some(tens), Some(ones)) = (read_digit(1), read_digit(2)) {
                    return (specifier, tens * 10 + ones);
                }
            }
            _ => {}
        }

        let mut digits = 0;
        let mut index = 1;

        while index < format.len() && digits < 10 {
            let Some(digit) = read_digit(index) else {
                break;
            };

            digits = digits * 10 + digit;
            index += 1;
        }

        if index == format.len() || format[index] == '\0' {
            return (specifier, digits);
        }
    }

    let is_standard = format.first().is_none_or(|&character| character == '\0');

    (if is_standard { 'G' } else { '\0' }, -1)
}

fn push_digit(output: &mut String, number: &NumberBuffer, cursor: &mut usize) {
    output.push(next_digit(number, cursor).unwrap_or('0'));
}

fn next_digit(number: &NumberBuffer, cursor: &mut usize) -> Option<char> {
    let digit = number.digit(*cursor);

    (digit != 0).then(|| {
        *cursor += 1;

        char::from(digit)
    })
}

fn number_to_string(
    output: &mut String,
    number: &mut NumberBuffer,
    format: char,
    mut max_digits: i32,
    info: &NumberFormatInfo,
) -> Result<(), FormatError> {
    let min_digits;

    match format {
        'C' | 'c' => {
            min_digits = if max_digits >= 0 {
                max_digits
            } else {
                info.currency_decimal_digits
            };
            if max_digits < 0 {
                max_digits = info.currency_decimal_digits;
            }

            round_number(number, number.scale + max_digits);
            format_currency(output, number, min_digits, max_digits, info);
        }
        'F' | 'f' => {
            if max_digits < 0 {
                max_digits = info.number_decimal_digits;
            }

            min_digits = max_digits;
            round_number(number, number.scale + max_digits);
            if number.sign {
                output.push_str(info.negative_sign);
            }

            format_fixed_point(
                output,
                number,
                min_digits,
                max_digits,
                None,
                info.number_decimal_separator,
                "",
            );
        }
        'N' | 'n' => {
            if max_digits < 0 {
                max_digits = info.number_decimal_digits;
            }

            min_digits = max_digits;
            round_number(number, number.scale + max_digits);
            format_number(output, number, min_digits, max_digits, info);
        }
        'E' | 'e' => {
            if max_digits < 0 {
                max_digits = 6;
            }

            min_digits = max_digits;
            max_digits += 1;
            round_number(number, max_digits);
            if number.sign {
                output.push_str(info.negative_sign);
            }

            format_scientific(output, number, min_digits, max_digits, info, format);
        }
        'G' | 'g' => {
            if max_digits < 1 {
                max_digits = number.precision;
            }

            min_digits = max_digits;
            round_number(number, max_digits);
            if number.sign {
                output.push_str(info.negative_sign);
            }

            let exponent_char = if format == 'G' { 'E' } else { 'e' };

            format_general(
                output,
                number,
                min_digits,
                max_digits,
                info,
                exponent_char,
                false,
            );
        }
        'P' | 'p' => {
            if max_digits < 0 {
                max_digits = info.percent_decimal_digits;
            }

            min_digits = max_digits;
            number.scale += 2;
            round_number(number, number.scale + max_digits);
            format_percent(output, number, min_digits, max_digits, info);
        }
        _ => return Err(FormatError),
    }

    Ok(())
}

#[allow(clippy::too_many_lines)]
fn number_to_string_format(
    output: &mut String,
    number: &mut NumberBuffer,
    format: &[char],
    info: &NumberFormatInfo,
) {
    let length = format.len();
    let mut digit_count;
    let mut decimal_position;
    let mut first_digit;
    let mut last_digit;
    let mut is_scientific;
    let mut thousand_position;
    let mut thousand_count = 0;
    let mut has_thousand_separators;
    let mut scale_adjustment;

    let initial_section = if number.digit(0) == 0 {
        2
    } else if number.sign {
        1
    } else {
        0
    };
    let mut section_start = find_section(format, initial_section);

    loop {
        digit_count = 0;
        decimal_position = -1;
        first_digit = NO_DIGIT;
        last_digit = 0;
        is_scientific = false;
        thousand_position = -1;
        has_thousand_separators = false;
        scale_adjustment = 0;

        let mut format_index = section_start;

        while format_index < length {
            let character = format[format_index];

            format_index += 1;
            if character == '\0' || character == ';' {
                break;
            }

            match character {
                '#' => digit_count += 1,
                '0' => {
                    if first_digit == NO_DIGIT {
                        first_digit = digit_count;
                    }

                    digit_count += 1;
                    last_digit = digit_count;
                }
                '.' => {
                    if decimal_position < 0 {
                        decimal_position = digit_count;
                    }
                }
                ',' => {
                    if digit_count > 0 && decimal_position < 0 {
                        if thousand_position >= 0 {
                            if thousand_position == digit_count {
                                thousand_count += 1;
                                continue;
                            }

                            has_thousand_separators = true;
                        }

                        thousand_position = digit_count;
                        thousand_count = 1;
                    }
                }
                '%' => scale_adjustment += 2,
                '\u{2030}' => scale_adjustment += 3,
                '\'' | '"' => skip_quote_span(format, &mut format_index, character),
                '\\' => {
                    if format_index < length && format[format_index] != '\0' {
                        format_index += 1;
                    }
                }
                'E' | 'e' => {
                    let read_char = |index: usize| format.get(index).copied();

                    if read_char(format_index) == Some('0')
                        || (matches!(read_char(format_index), Some('+' | '-'))
                            && read_char(format_index + 1) == Some('0'))
                    {
                        format_index += 1;
                        while read_char(format_index) == Some('0') {
                            format_index += 1;
                        }

                        is_scientific = true;
                    }
                }
                _ => {}
            }
        }

        if decimal_position < 0 {
            decimal_position = digit_count;
        }

        if thousand_position >= 0 {
            if thousand_position == decimal_position {
                scale_adjustment -= thousand_count * 3;
            } else {
                has_thousand_separators = true;
            }
        }

        if number.digit(0) != 0 {
            number.scale += scale_adjustment;

            let round_position = if is_scientific {
                digit_count
            } else {
                number.scale + digit_count - decimal_position
            };

            round_number(number, round_position);
            if number.digit(0) == 0 {
                let zero_section_start = find_section(format, 2);

                if zero_section_start != section_start {
                    section_start = zero_section_start;
                    continue;
                }
            }
        } else {
            number.sign = false;
            number.scale = 0;
        }

        break;
    }

    first_digit = if first_digit < decimal_position {
        decimal_position - first_digit
    } else {
        0
    };
    last_digit = if last_digit > decimal_position {
        decimal_position - last_digit
    } else {
        0
    };

    let (mut digit_position, mut scale_offset) = if is_scientific {
        (decimal_position, 0)
    } else {
        (
            number.scale.max(decimal_position),
            number.scale - decimal_position,
        )
    };
    let mut format_index = section_start;

    let mut separators: Vec<i32> = Vec::new();

    if has_thousand_separators && !info.number_group_separator.is_empty() {
        let groups = info.number_group_sizes;
        let mut group_index = 0;
        let mut group_total = groups.first().copied().unwrap_or(0);
        let mut group_size = group_total;
        let total_digits = digit_position + scale_offset.min(0);
        let integer_digit_count = first_digit.max(total_digits);

        while integer_digit_count > group_total {
            if group_size == 0 {
                break;
            }

            separators.push(group_total);
            if group_index + 1 < groups.len() {
                group_index += 1;
                group_size = groups[group_index];
            }

            group_total += group_size;
        }
    }

    let push_group_separator =
        |separators: &mut Vec<i32>, output: &mut String, digit_position: i32| {
            if has_thousand_separators
                && digit_position > 1
                && separators
                    .last()
                    .is_some_and(|&separator_position| digit_position == separator_position + 1)
            {
                output.push_str(info.number_group_separator);
                separators.pop();
            }
        };

    if number.sign && section_start == 0 {
        output.push_str(info.negative_sign);
    }

    let mut has_decimal_separator = false;
    let mut cursor = 0;

    while format_index < length {
        let character = format[format_index];

        format_index += 1;
        if character == '\0' || character == ';' {
            break;
        }

        if scale_offset > 0 && matches!(character, '#' | '0' | '.') {
            while scale_offset > 0 {
                push_digit(output, number, &mut cursor);
                push_group_separator(&mut separators, output, digit_position);
                digit_position -= 1;
                scale_offset -= 1;
            }
        }

        match character {
            '#' | '0' => {
                let digit = if scale_offset < 0 {
                    scale_offset += 1;

                    (digit_position <= first_digit).then_some('0')
                } else {
                    next_digit(number, &mut cursor).or((digit_position > last_digit).then_some('0'))
                };

                if let Some(digit) = digit {
                    output.push(digit);
                    push_group_separator(&mut separators, output, digit_position);
                }

                digit_position -= 1;
            }
            '.' => {
                if digit_position != 0 || has_decimal_separator {
                    continue;
                }

                if last_digit < 0 || (decimal_position < digit_count && number.digit(cursor) != 0) {
                    output.push_str(info.number_decimal_separator);
                    has_decimal_separator = true;
                }
            }
            '\u{2030}' => output.push_str(info.per_mille_symbol),
            '%' => output.push_str(info.percent_symbol),
            ',' => {}
            '\'' | '"' => {
                while format_index < length
                    && format[format_index] != '\0'
                    && format[format_index] != character
                {
                    output.push(format[format_index]);
                    format_index += 1;
                }

                if format_index < length && format[format_index] != '\0' {
                    format_index += 1;
                }
            }
            '\\' => {
                if format_index < length && format[format_index] != '\0' {
                    output.push(format[format_index]);
                    format_index += 1;
                }
            }
            'E' | 'e' => {
                let read_char = |index: usize| format.get(index).copied();

                if is_scientific {
                    let mut has_positive_sign = false;
                    let mut zero_count = 0;

                    if read_char(format_index) == Some('0') {
                        zero_count += 1;
                    } else if read_char(format_index) == Some('+')
                        && read_char(format_index + 1) == Some('0')
                    {
                        has_positive_sign = true;
                    } else if !(read_char(format_index) == Some('-')
                        && read_char(format_index + 1) == Some('0'))
                    {
                        output.push(character);
                        continue;
                    }

                    format_index += 1;
                    while read_char(format_index) == Some('0') {
                        format_index += 1;
                        zero_count += 1;
                    }

                    let exponent = if number.digit(0) == 0 {
                        0
                    } else {
                        number.scale - decimal_position
                    };

                    format_exponent(
                        output,
                        info,
                        exponent,
                        character,
                        zero_count.min(MAX_EXPONENT_DIGITS),
                        has_positive_sign,
                    );
                    is_scientific = false;
                } else {
                    output.push(character);
                    if let Some(sign @ ('+' | '-')) = read_char(format_index) {
                        output.push(sign);
                        format_index += 1;
                    }

                    while read_char(format_index) == Some('0') {
                        output.push('0');
                        format_index += 1;
                    }
                }
            }
            _ => output.push(character),
        }
    }
}

fn skip_quote_span(format: &[char], format_index: &mut usize, quote: char) {
    while *format_index < format.len() && format[*format_index] != '\0' {
        let character = format[*format_index];

        *format_index += 1;
        if character == quote {
            break;
        }
    }
}

fn find_section(format: &[char], mut section: i32) -> usize {
    if section == 0 {
        return 0;
    }

    let length = format.len();
    let mut format_index = 0;

    loop {
        if format_index >= length {
            return 0;
        }

        let character = format[format_index];

        format_index += 1;

        match character {
            '\'' | '"' => skip_quote_span(format, &mut format_index, character),
            '\\' => {
                if format_index < length && format[format_index] != '\0' {
                    format_index += 1;
                }
            }
            ';' => {
                section -= 1;
                if section != 0 {
                    continue;
                }

                if format_index < length
                    && format[format_index] != '\0'
                    && format[format_index] != ';'
                {
                    return format_index;
                }

                return 0;
            }
            '\0' => return 0,
            _ => {}
        }
    }
}

fn round_number(number: &mut NumberBuffer, position: i32) {
    let mut index = 0;

    while (index as i32) < position && number.digit(index) != 0 {
        index += 1;
    }

    if index as i32 == position && number.digit(index) >= b'5' {
        while index > 0 && number.digit(index - 1) == b'9' {
            index -= 1;
        }

        if index > 0 {
            let digit = number.digit(index - 1);

            number.set_digit(index - 1, digit + 1);
        } else {
            number.scale += 1;
            number.set_digit(0, b'1');
            index = 1;
        }
    } else {
        while index > 0 && number.digit(index - 1) == b'0' {
            index -= 1;
        }
    }

    if index == 0 {
        number.scale = 0;
        number.sign = false;
    }

    number.set_digit(index, 0);
}

fn format_currency(
    output: &mut String,
    number: &NumberBuffer,
    min_digits: i32,
    max_digits: i32,
    info: &NumberFormatInfo,
) {
    let pattern = if number.sign {
        NEGATIVE_CURRENCY_FORMATS[info.currency_negative_pattern]
    } else {
        POSITIVE_CURRENCY_FORMATS[info.currency_positive_pattern]
    };

    for character in pattern.chars() {
        match character {
            '#' => format_fixed_point(
                output,
                number,
                min_digits,
                max_digits,
                Some(info.currency_group_sizes),
                info.currency_decimal_separator,
                info.currency_group_separator,
            ),
            '-' => output.push_str(info.negative_sign),
            '$' => output.push_str(info.currency_symbol),
            _ => output.push(character),
        }
    }
}

fn format_fixed_point(
    output: &mut String,
    number: &NumberBuffer,
    _min_digits: i32,
    mut max_digits: i32,
    groups: Option<&[i32]>,
    decimal_separator: &str,
    group_separator: &str,
) {
    let mut digit_position = number.scale;
    let mut cursor = 0;

    if digit_position > 0 {
        if let Some(groups) = groups {
            let mut group_size = 0;

            if let Some(&first_group_size) = groups.first() {
                let mut group_index = 0;
                let mut group_total = first_group_size;

                while digit_position > group_total {
                    if groups[group_index] == 0 {
                        break;
                    }

                    if group_index + 1 < groups.len() {
                        group_index += 1;
                    }

                    group_total += groups[group_index];
                }

                group_size = if group_total == 0 {
                    0
                } else {
                    first_group_size
                };
            }

            let integer_digit_count = usize::try_from(digit_position).expect("positive");
            let available_digit_count = integer_digit_count.min(number.len());
            let mut reversed_digits: Vec<char> = Vec::with_capacity(integer_digit_count * 2);
            let mut group_index = 0;
            let mut digit_count = 0;

            for index in (0..integer_digit_count).rev() {
                reversed_digits.push(if index < available_digit_count {
                    char::from(number.digit(index))
                } else {
                    '0'
                });
                if group_size > 0 {
                    digit_count += 1;
                    if digit_count == group_size && index != 0 {
                        reversed_digits.extend(group_separator.chars().rev());
                        if group_index + 1 < groups.len() {
                            group_index += 1;
                            group_size = groups[group_index];
                        }

                        digit_count = 0;
                    }
                }
            }

            output.extend(reversed_digits.iter().rev());
            cursor = available_digit_count;
        } else {
            loop {
                push_digit(output, number, &mut cursor);
                digit_position -= 1;
                if digit_position <= 0 {
                    break;
                }
            }
        }
    } else {
        output.push('0');
    }

    if max_digits > 0 {
        output.push_str(decimal_separator);
        if digit_position < 0 {
            let zero_count = (-digit_position).min(max_digits);

            output.extend(std::iter::repeat_n('0', zero_count as usize));
            max_digits -= zero_count;
        }

        while max_digits > 0 {
            push_digit(output, number, &mut cursor);
            max_digits -= 1;
        }
    }
}

fn format_number(
    output: &mut String,
    number: &NumberBuffer,
    min_digits: i32,
    max_digits: i32,
    info: &NumberFormatInfo,
) {
    let pattern = if number.sign {
        NEGATIVE_NUMBER_FORMATS[info.number_negative_pattern]
    } else {
        POSITIVE_NUMBER_FORMAT
    };

    for character in pattern.chars() {
        match character {
            '#' => format_fixed_point(
                output,
                number,
                min_digits,
                max_digits,
                Some(info.number_group_sizes),
                info.number_decimal_separator,
                info.number_group_separator,
            ),
            '-' => output.push_str(info.negative_sign),
            _ => output.push(character),
        }
    }
}

fn format_scientific(
    output: &mut String,
    number: &NumberBuffer,
    _min_digits: i32,
    mut max_digits: i32,
    info: &NumberFormatInfo,
    exponent_char: char,
) {
    let mut cursor = 0;

    push_digit(output, number, &mut cursor);
    if max_digits != 1 {
        output.push_str(info.number_decimal_separator);
    }

    loop {
        max_digits -= 1;
        if max_digits <= 0 {
            break;
        }

        push_digit(output, number, &mut cursor);
    }

    let exponent = if number.digit(0) == 0 {
        0
    } else {
        number.scale - 1
    };

    format_exponent(output, info, exponent, exponent_char, 3, true);
}

fn format_exponent(
    output: &mut String,
    info: &NumberFormatInfo,
    value: i32,
    exponent_char: char,
    min_digits: i32,
    has_positive_sign: bool,
) {
    output.push(exponent_char);
    if value < 0 {
        output.push_str(info.negative_sign);
    } else if has_positive_sign {
        output.push_str(info.positive_sign);
    }

    let magnitude = value.unsigned_abs();

    if magnitude != 0 || min_digits > 0 {
        let width = usize::try_from(min_digits.max(0)).expect("not negative");
        let _ = write!(output, "{magnitude:0width$}");
    }
}

fn format_general(
    output: &mut String,
    number: &NumberBuffer,
    _min_digits: i32,
    max_digits: i32,
    info: &NumberFormatInfo,
    exponent_char: char,
    suppress_scientific: bool,
) {
    let mut digit_position = number.scale;
    let mut is_scientific = false;

    if !suppress_scientific && (digit_position > max_digits || digit_position < -3) {
        digit_position = 1;
        is_scientific = true;
    }

    let mut cursor = 0;

    if digit_position > 0 {
        loop {
            push_digit(output, number, &mut cursor);
            digit_position -= 1;
            if digit_position <= 0 {
                break;
            }
        }
    } else {
        output.push('0');
    }

    if number.digit(cursor) != 0 || digit_position < 0 {
        output.push_str(info.number_decimal_separator);
        while digit_position < 0 {
            output.push('0');
            digit_position += 1;
        }

        while let Some(digit) = next_digit(number, &mut cursor) {
            output.push(digit);
        }
    }

    if is_scientific {
        format_exponent(output, info, number.scale - 1, exponent_char, 2, true);
    }
}

fn format_percent(
    output: &mut String,
    number: &NumberBuffer,
    min_digits: i32,
    max_digits: i32,
    info: &NumberFormatInfo,
) {
    let pattern = if number.sign {
        NEGATIVE_PERCENT_FORMATS[info.percent_negative_pattern]
    } else {
        POSITIVE_PERCENT_FORMATS[info.percent_positive_pattern]
    };

    for character in pattern.chars() {
        match character {
            '#' => format_fixed_point(
                output,
                number,
                min_digits,
                max_digits,
                Some(info.percent_group_sizes),
                info.percent_decimal_separator,
                info.percent_group_separator,
            ),
            '-' => output.push_str(info.negative_sign),
            '%' => output.push_str(info.percent_symbol),
            _ => output.push(character),
        }
    }
}
