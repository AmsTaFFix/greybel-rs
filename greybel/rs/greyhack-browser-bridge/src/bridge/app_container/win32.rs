#![allow(unsafe_code)]

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

pub fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(std::iter::once(0)).collect()
}

/// # Safety
/// `text` is NUL-terminated.
pub unsafe fn length(text: *const u16) -> usize {
    let mut length = 0;

    // SAFETY: guaranteed by the caller.
    while unsafe { *text.add(length) } != 0 {
        length += 1;
    }

    length
}

/// The size of a Windows structure, which fits in the `u32` fields that store it.
#[allow(clippy::cast_possible_truncation)]
pub const fn struct_size<T>() -> u32 {
    size_of::<T>() as u32
}

pub const fn hresult_from_win32(error: u32) -> i32 {
    ((error & 0xFFFF) | 0x8007_0000).cast_signed()
}

/// An argument as the C runtime parses command lines: quoted, with backslashes before quotes doubled.
pub fn quote(argument: &OsStr) -> String {
    let argument = argument.to_string_lossy();
    let mut text = String::from('"');
    let mut backslashes = 0;

    for character in argument.chars() {
        match character {
            '\\' => backslashes += 1,
            '"' => {
                text.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                backslashes = 0;
            }
            _ => {
                text.extend(std::iter::repeat_n('\\', backslashes));
                backslashes = 0;
            }
        }

        if character != '\\' {
            text.push(character);
        }
    }

    text.extend(std::iter::repeat_n('\\', backslashes * 2));
    text.push('"');

    text
}
