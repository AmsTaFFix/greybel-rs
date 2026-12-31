use greybel_interpreter::{EncodedText, PrintOptions, Value, Vm, native};
use greyhack_behaviour::hash_password;
use mono_number::NumberStyles;

use crate::error::IntrinsicError;
use crate::game::LoginEncryption;
use crate::regex::{HostRegexEngine, RegexError, RegexOptions, parse_options};

const MAX_CHAR_CODE: u32 = 0xFFFF;
const DOT: &str = ".";
const DOT_WARNING: &str =
    "<color=yellow>Warning: to split using the dot character you must use split(\"\\.\")</color>";

fn is_valid_char(code: u32) -> bool {
    code <= MAX_CHAR_CODE && char::from_u32(code).is_some()
}

#[native]
pub fn from_code_point(
    #[default(65)]
    #[name = "codePoint"]
    code_point: i32,
) -> Result<String, IntrinsicError> {
    u32::try_from(code_point)
        .ok()
        .filter(|&code| is_valid_char(code))
        .and_then(char::from_u32)
        .map(String::from)
        .ok_or(IntrinsicError::InvalidChar)
}

#[native(method)]
pub fn code(vm: &mut Vm, this: &Value) -> Result<f64, IntrinsicError> {
    if this.is_null() {
        return Ok(0.0);
    }

    let text = vm.heap().display(this).to_string();
    let first = text.chars().next().ok_or(IntrinsicError::EmptyCode)?;
    let code = u32::from(first);

    if !is_valid_char(code) {
        return Err(IntrinsicError::InvalidCode);
    }

    Ok(f64::from(code))
}

#[native]
pub fn md5(vm: &mut Vm, value: &Value) -> Result<String, IntrinsicError> {
    LoginEncryption::deny_in(vm, "md5")?;

    value
        .as_str()
        .map(hash_password)
        .ok_or(IntrinsicError::InvalidArguments("md5"))
}

fn as_strings<const N: usize>(values: [&Value; N]) -> Option<[&str; N]> {
    let mut texts = [""; N];

    for (text, value) in texts.iter_mut().zip(values) {
        *text = value.as_str()?;
    }

    Some(texts)
}

fn parse_option(option: &str, intrinsic: &'static str) -> Result<RegexOptions, IntrinsicError> {
    parse_options(option).ok_or(IntrinsicError::InvalidRegexOption(intrinsic))
}

fn map_regex_error(error: RegexError, intrinsic: &'static str) -> IntrinsicError {
    match error {
        RegexError::Timeout => IntrinsicError::RegexTimeout(intrinsic),
        RegexError::Failure(message) | RegexError::NativeLimit(message) => {
            IntrinsicError::InvalidPattern(message)
        }
    }
}

#[native(method)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Native host extraction clones the VM's regex engine handle"
)]
pub fn split(
    vm: &mut Vm,
    #[host] regex: HostRegexEngine,
    this: &Value,
    pattern: &Value,
    #[default("none")]
    #[name = "regexOptions"]
    options: &Value,
) -> Result<Value, IntrinsicError> {
    const NAME: &str = "split";
    let Some([text, pattern, options]) = as_strings([this, pattern, options]) else {
        return Ok(Value::Null);
    };

    let option = parse_option(options, NAME)?;

    if pattern.is_empty() {
        let Value::String(subject) = this else {
            return Ok(Value::Null);
        };
        let heap = vm.heap();
        let units = EncodedText::new(subject, heap.string_encoding());
        let characters: Vec<Value> = (0..)
            .map_while(|at| units.get(at))
            .map(Value::from)
            .collect();

        return Ok(Value::List(vm.heap_mut().add_list(characters)));
    }

    if pattern == DOT {
        vm.stdout().print(DOT_WARNING, PrintOptions::default());
    }

    let parts: Vec<Value> = regex
        .split(text, pattern, option)
        .map_err(|error| map_regex_error(error, NAME))?
        .into_iter()
        .map(Value::from)
        .collect();

    Ok(Value::List(vm.heap_mut().add_list(parts)))
}

#[native(method)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Native host extraction clones the VM's regex engine handle"
)]
pub fn replace_regex(
    #[host] regex: HostRegexEngine,
    this: &Value,
    pattern: &Value,
    newval: &Value,
    #[default("none")]
    #[name = "regexOptions"]
    options: &Value,
) -> Result<Value, IntrinsicError> {
    const NAME: &str = "replace";
    let Some([text, pattern, replacement, options]) = as_strings([this, pattern, newval, options])
    else {
        return Err(IntrinsicError::RequiresString(NAME));
    };

    if pattern.is_empty() {
        return Err(IntrinsicError::EmptyPattern(NAME));
    }

    let option = parse_option(options, NAME)?;

    if text.is_empty() {
        return Ok(this.clone());
    }

    let replaced_text = regex
        .replace(text, pattern, replacement, option)
        .map_err(|error| map_regex_error(error, NAME))?;

    Ok(Value::from(replaced_text))
}

#[native(method)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Native host extraction clones the VM's regex engine handle"
)]
pub fn is_match(
    #[host] regex: HostRegexEngine,
    this: &Value,
    pattern: &Value,
    #[default("none")]
    #[name = "regexOptions"]
    options: &Value,
) -> Result<bool, IntrinsicError> {
    const NAME: &str = "is_match";
    let Some([text, pattern, options]) = as_strings([this, pattern, options]) else {
        return Err(IntrinsicError::RequiresString(NAME));
    };

    if pattern.is_empty() {
        return Err(IntrinsicError::EmptyPattern(NAME));
    }

    let option = parse_option(options, NAME)?;

    match regex.is_match(text, pattern, option) {
        Ok(is_match) => Ok(is_match),
        Err(RegexError::Timeout) => Err(IntrinsicError::RegexTimeout(NAME)),
        Err(RegexError::Failure(_)) => Ok(false),
        Err(RegexError::NativeLimit(message)) => Err(IntrinsicError::InvalidPattern(message)),
    }
}

#[native(method)]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Native host extraction clones the VM's regex engine handle"
)]
#[expect(
    clippy::cast_precision_loss,
    reason = "GreyScript exposes regex match offsets as f64 numbers"
)]
pub fn matches(
    vm: &mut Vm,
    #[host] regex: HostRegexEngine,
    this: &Value,
    pattern: &Value,
    #[default("none")]
    #[name = "regexOptions"]
    options: &Value,
) -> Result<Value, IntrinsicError> {
    const NAME: &str = "matches";
    let Some([text, pattern, options]) = as_strings([this, pattern, options]) else {
        return Err(IntrinsicError::RequiresString(NAME));
    };

    if pattern.is_empty() {
        return Err(IntrinsicError::EmptyPattern("is_match"));
    }

    let option = parse_option(options, NAME)?;
    let entries: Vec<(Value, Value)> = regex
        .matches(text, pattern, option)
        .map_err(|error| map_regex_error(error, NAME))?
        .into_iter()
        .map(|hit| (Value::from(hit.index as f64), Value::from(hit.value)))
        .collect();

    Ok(Value::Map(vm.heap_mut().add_map_from(entries)))
}

#[native(method)]
pub fn trim(this: &Value) -> Option<&str> {
    this.as_str().map(str::trim)
}

#[native(method)]
#[expect(
    clippy::cast_precision_loss,
    reason = "GreyScript exposes string offsets as f64 numbers"
)]
pub fn last_index_of(
    vm: &mut Vm,
    this: &Value,
    #[name = "searchStr"] search: &Value,
) -> Option<f64> {
    let (Value::String(subject), Some(search)) = (this, search.as_str()) else {
        return None;
    };
    let units = vm.heap().text_units(subject);
    let match_index = if search.is_empty() {
        Some(units.len().saturating_sub(1))
    } else {
        subject.rfind(search).map(|at| units.units_before(at))
    };

    Some(match_index.map_or(-1.0, |at| at as f64))
}

#[native(method)]
pub fn to_int(#[default(0)] this: &Value) -> Value {
    match this {
        Value::Number(_) => this.clone(),
        Value::String(text) => match mono_number::parse_f64(text, NumberStyles::ANY) {
            Some(number) => Value::from(number),
            None => this.clone(),
        },
        _ => Value::Null,
    }
}
