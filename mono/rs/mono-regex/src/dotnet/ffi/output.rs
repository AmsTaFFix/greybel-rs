#![allow(unsafe_code)]

use std::ptr;

use super::mono_regex_free;

/// Maps to `Result` in `mono/dotnet/mono-regex/src/Result.cs`.
#[repr(C)]
pub(super) struct RawOutput {
    status: i32,
    is_match: i32,
    text: *mut u16,
    text_length: i32,
    numbers: *mut i32,
    numbers_length: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Timeout,
    Failure,
}

pub struct Output {
    pub status: Status,
    pub is_match: bool,
    pub text: Vec<u16>,
    pub numbers: Vec<i32>,
}

pub(super) fn call(invoke: impl FnOnce(*mut RawOutput)) -> Output {
    let mut raw_output = RawOutput {
        status: 0,
        is_match: 0,
        text: ptr::null_mut(),
        text_length: 0,
        numbers: ptr::null_mut(),
        numbers_length: 0,
    };

    invoke(&raw mut raw_output);

    let output = unsafe {
        Output {
            status: match raw_output.status {
                0 => Status::Ok,
                1 => Status::Timeout,
                _ => Status::Failure,
            },
            is_match: raw_output.is_match != 0,
            text: copy(raw_output.text, raw_output.text_length),
            numbers: copy(raw_output.numbers, raw_output.numbers_length),
        }
    };

    unsafe { mono_regex_free(&raw mut raw_output) };

    output
}

/// # Safety
///
/// `data` must point to `length` initialized values, or `length` must be 0.
unsafe fn copy<T: Copy>(data: *const T, length: i32) -> Vec<T> {
    match usize::try_from(length) {
        Ok(length) if length > 0 && !data.is_null() => {
            unsafe { std::slice::from_raw_parts(data, length) }.to_vec()
        }
        _ => Vec::new(),
    }
}
