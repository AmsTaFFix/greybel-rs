use super::Vm;
use crate::error::{IsaDepthLimit, RuntimeError, RuntimeErrorKind};
use crate::value::{Map, Value};

pub(crate) trait Implementation {
    const ISA_DEPTH: usize;
    const READS_MISSING_SELF: bool;

    fn resolve_unindexable(base: &Value) -> Result<(Value, Option<Map>), RuntimeError>;
    fn resolve_non_numeric_index(key: &Value, list: bool) -> Result<i32, RuntimeError>;
    fn create_out_of_range_error(
        vm: &Vm,
        base: &Value,
        key: &Value,
        index: i32,
        len: usize,
    ) -> RuntimeError;

    fn create_missing_null_key_error(vm: &Vm) -> RuntimeError;
    fn resolve_isa_loop(limit: IsaDepthLimit) -> Result<(Value, Option<Map>), RuntimeError>;
}

pub(crate) struct GreyHack;

pub(crate) struct MiniScript;

impl Implementation for GreyHack {
    const ISA_DEPTH: usize = 1000;
    const READS_MISSING_SELF: bool = true;

    fn resolve_unindexable(_base: &Value) -> Result<(Value, Option<Map>), RuntimeError> {
        Ok((Value::Null, None))
    }

    fn resolve_non_numeric_index(key: &Value, list: bool) -> Result<i32, RuntimeError> {
        match (key, list) {
            (Value::Null, true) => Err(RuntimeError::from(RuntimeErrorKind::NullListIndex)),
            (Value::Null, false) => Err(RuntimeError::from(RuntimeErrorKind::NullStringIndex)),
            _ => Ok(0),
        }
    }

    fn create_out_of_range_error(
        _vm: &Vm,
        base: &Value,
        _key: &Value,
        index: i32,
        len: usize,
    ) -> RuntimeError {
        let len = i64::try_from(len).unwrap_or(i64::MAX);

        RuntimeError::from(RuntimeErrorKind::IndexOutOfRange {
            kind: base.type_name(),
            index,
            min: -len,
            max: len - 1,
        })
    }

    fn create_missing_null_key_error(_vm: &Vm) -> RuntimeError {
        RuntimeError::from(RuntimeErrorKind::NullMapKey)
    }

    fn resolve_isa_loop(_limit: IsaDepthLimit) -> Result<(Value, Option<Map>), RuntimeError> {
        Ok((Value::Null, None))
    }
}

impl Implementation for MiniScript {
    const ISA_DEPTH: usize = 256;
    const READS_MISSING_SELF: bool = false;

    fn resolve_unindexable(base: &Value) -> Result<(Value, Option<Map>), RuntimeError> {
        let kind = match base {
            Value::Null => RuntimeErrorKind::IndexIntoNull,
            _ => RuntimeErrorKind::NotIndexable,
        };

        Err(RuntimeError::from(kind))
    }

    fn resolve_non_numeric_index(_key: &Value, list: bool) -> Result<i32, RuntimeError> {
        Err(RuntimeError::from(RuntimeErrorKind::IndexNotNumeric {
            kind: if list { "List" } else { "String" },
        }))
    }

    fn create_out_of_range_error(
        vm: &Vm,
        base: &Value,
        key: &Value,
        _index: i32,
        _len: usize,
    ) -> RuntimeError {
        RuntimeError::from(RuntimeErrorKind::ElementOutOfRange {
            kind: base.type_name(),
            index: vm.heap.display(key).to_string(),
        })
    }

    fn create_missing_null_key_error(vm: &Vm) -> RuntimeError {
        vm.create_missing_key_error(&Value::Null)
    }

    fn resolve_isa_loop(limit: IsaDepthLimit) -> Result<(Value, Option<Map>), RuntimeError> {
        Err(limit.into())
    }
}
