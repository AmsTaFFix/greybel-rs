use std::ffi::c_char;

use super::library::Functions;
use super::types::UlString;

/// A `ULString` the renderer owns and destroys on drop.
pub struct OwnedString<'a> {
    functions: &'a Functions,
    pub handle: UlString,
}

impl<'a> OwnedString<'a> {
    pub fn new(functions: &'a Functions, text: &str) -> Self {
        Self {
            functions,
            handle: create(functions, text),
        }
    }
}

impl Drop for OwnedString<'_> {
    fn drop(&mut self) {
        // SAFETY: the handle came from `ulCreateStringUTF8` and is destroyed once.
        unsafe { (self.functions.destroy_string)(self.handle) }
    }
}

/// A string Ultralight takes ownership of.
pub fn create(functions: &Functions, text: &str) -> UlString {
    // SAFETY: the pointer and length describe `text`, which Ultralight copies.
    unsafe { (functions.create_string_utf8)(text.as_ptr().cast::<c_char>(), text.len()) }
}

/// Copies a `ULString` Ultralight owns; a null handle reads as an empty string.
pub fn read(functions: &Functions, handle: UlString) -> String {
    if handle.is_null() {
        return String::new();
    }

    // SAFETY: Ultralight's strings are UTF-8 with the given length and live for the duration of the call.
    unsafe {
        let data = (functions.string_get_data)(handle);
        let length = (functions.string_get_length)(handle);

        if data.is_null() || length == 0 {
            return String::new();
        }

        String::from_utf8_lossy(std::slice::from_raw_parts(data.cast::<u8>(), length)).into_owned()
    }
}
