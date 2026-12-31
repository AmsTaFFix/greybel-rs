use greybel_interpreter::{Heap, Map, Value};

use crate::error::IntrinsicError;

pub(in crate::game) fn parse_options(
    value: &Value,
    intrinsic: &'static str,
) -> Result<Option<Map>, IntrinsicError> {
    match value {
        Value::Null => Ok(None),
        Value::Map(map) => Ok(Some(*map)),
        _ => Err(IntrinsicError::InvalidArguments(intrinsic)),
    }
}

pub(in crate::game) fn find_option<'h>(
    heap: &'h Heap,
    map: Option<Map>,
    key: &str,
) -> Option<&'h Value> {
    map.and_then(|map| map.get(heap, &Value::from(key)))
        .filter(|value| !value.is_null())
}

pub(in crate::game) fn parse_string_option(
    heap: &Heap,
    map: Option<Map>,
    key: &str,
    intrinsic: &'static str,
) -> Result<Option<String>, IntrinsicError> {
    find_option(heap, map, key)
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or(IntrinsicError::InvalidArguments(intrinsic))
        })
        .transpose()
}
