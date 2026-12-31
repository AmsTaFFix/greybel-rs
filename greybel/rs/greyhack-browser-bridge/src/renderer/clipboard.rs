#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr;

use super::input::InputDispatch;
use super::outbox::Outbox;
use super::ultralight::text::{OwnedString, read};
use super::ultralight::types::{UlClipboard, UlClipboardData};
use super::ultralight::{Functions, Ultralight};
use crate::protocol::renderer::Clipboard;

/// Ultralight's clipboard: copies go to the bridge, and a paste reads only the text the bridge sent with the current
/// input.
pub struct PageClipboard;

impl PageClipboard {
    const TEXT_TYPE: &str = "text/plain";

    pub fn register(functions: &Functions) {
        // SAFETY: the callbacks match Ultralight's signatures.
        unsafe {
            (functions.platform_set_clipboard)(UlClipboard {
                user_data: ptr::null_mut(),
                clear,
                read: read_clipboard,
                write,
            });
        }
    }
}

unsafe extern "C" fn clear(_data: *mut c_void) {}

unsafe extern "C" fn read_clipboard(_data: *mut c_void) -> UlClipboardData {
    let (Some(functions), Some(text)) = (Ultralight::functions(), InputDispatch::clipboard())
    else {
        return ptr::null_mut();
    };
    let text = OwnedString::new(functions, &text);

    // SAFETY: Ultralight owns the returned payload and copies the text.
    unsafe { (functions.create_clipboard_data_from_text)(text.handle) }
}

unsafe extern "C" fn write(_data: *mut c_void, data: UlClipboardData) {
    let Some((view, operation)) = InputDispatch::clipboard_write() else {
        return;
    };
    let Some(functions) = Ultralight::functions() else {
        return;
    };
    let text_type = OwnedString::new(functions, PageClipboard::TEXT_TYPE);
    // SAFETY: `data` is valid during the callback; the renderer destroys the returned string.
    let text = unsafe {
        let handle = (functions.clipboard_data_get_text)(data, text_type.handle);
        let text = read(functions, handle);

        if !handle.is_null() {
            (functions.destroy_string)(handle);
        }

        text
    };

    Outbox::push(Clipboard {
        view,
        operation,
        text: text.into(),
    });
}
