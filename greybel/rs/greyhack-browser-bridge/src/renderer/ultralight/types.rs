//! Types of Ultralight's C API (`Ultralight/CAPI/*.h`) and of JavaScriptCore's C API.

use std::ffi::c_void;

macro_rules! opaque {
    ($($name:ident),* $(,)?) => {
        $(
            #[repr(C)]
            pub struct $name {
                _private: [u8; 0],
            }
        )*
    };
}

opaque!(
    UlConfigData,
    UlRendererData,
    UlViewConfigData,
    UlViewData,
    UlSessionData,
    UlSurfaceData,
    UlBitmapData,
    UlImageSourceData,
    UlBufferData,
    UlClipboardDataData,
    UlStringData,
    UlKeyEventData,
    UlMouseEventData,
    UlScrollEventData,
    JsContextData,
    JsValueData,
    JsStringData,
);

pub type UlConfig = *mut UlConfigData;
pub type UlRenderer = *mut UlRendererData;
pub type UlViewConfig = *mut UlViewConfigData;
pub type UlView = *mut UlViewData;
pub type UlSession = *mut UlSessionData;
pub type UlSurface = *mut UlSurfaceData;
pub type UlBitmap = *mut UlBitmapData;
pub type UlImageSource = *mut UlImageSourceData;
pub type UlBuffer = *mut UlBufferData;
pub type UlClipboardData = *mut UlClipboardDataData;
pub type UlString = *mut UlStringData;
pub type UlKeyEvent = *mut UlKeyEventData;
pub type UlMouseEvent = *mut UlMouseEventData;
pub type UlScrollEvent = *mut UlScrollEventData;

pub type JsContextRef = *const JsContextData;
pub type JsValueRef = *const JsValueData;
pub type JsObjectRef = *mut JsValueData;
pub type JsStringRef = *mut JsStringData;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UlIntRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl UlIntRect {
    pub fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }
}

/// `ULBitmapFormat::kBitmapFormat_BGRA8_UNORM_SRGB`.
pub const BITMAP_FORMAT_BGRA8_UNORM_SRGB: u32 = 1;

/// `ULKeyEventType`.
pub mod key_event_type {
    pub const KEY_DOWN: u32 = 0;
    pub const KEY_UP: u32 = 1;
    pub const RAW_KEY_DOWN: u32 = 2;
    pub const CHAR: u32 = 3;
}

/// `ULMouseEventType`.
pub mod mouse_event_type {
    pub const MOVE: u32 = 0;
    pub const DOWN: u32 = 1;
    pub const UP: u32 = 2;
}

/// `ULMouseButton`.
pub mod mouse_button {
    pub const NONE: u32 = 0;
    pub const LEFT: u32 = 1;
    pub const MIDDLE: u32 = 2;
    pub const RIGHT: u32 = 3;
}

/// `ULScrollEventType`.
pub mod scroll_event_type {
    pub const BY_PIXEL: u32 = 0;
    pub const BY_PAGE: u32 = 1;
}

pub type UlUserDataDestroyCallback = Option<unsafe extern "C" fn(*mut c_void)>;

pub type UlChangeCursorCallback = unsafe extern "C" fn(*mut c_void, UlView, i32);
pub type UlAddConsoleMessageCallback =
    unsafe extern "C" fn(*mut c_void, UlView, u32, u32, UlString, u32, u32, UlString);

pub type UlFrameCallback = unsafe extern "C" fn(*mut c_void, UlView, u64, bool, UlString);
pub type UlLoadFailureCallback =
    unsafe extern "C" fn(*mut c_void, UlView, u64, bool, UlString, UlString, UlString, i32);

pub type UlCreateChildViewCallback =
    unsafe extern "C" fn(*mut c_void, UlView, UlString, UlString, bool, UlIntRect) -> UlView;

pub type UlDownloadRequestCallback =
    unsafe extern "C" fn(*mut c_void, UlView, u32, UlString) -> bool;

#[repr(C)]
pub struct UlFileSystem {
    pub file_exists: unsafe extern "C" fn(UlString) -> bool,
    pub get_file_mime_type: unsafe extern "C" fn(UlString) -> UlString,
    pub get_file_charset: unsafe extern "C" fn(UlString) -> UlString,
    pub open_file: unsafe extern "C" fn(UlString) -> UlBuffer,
}

#[repr(C)]
pub struct UlClipboard {
    pub user_data: *mut c_void,
    pub clear: unsafe extern "C" fn(*mut c_void),
    pub read: unsafe extern "C" fn(*mut c_void) -> UlClipboardData,
    pub write: unsafe extern "C" fn(*mut c_void, UlClipboardData),
}

#[repr(C)]
pub struct UlLogger {
    pub log_message: unsafe extern "C" fn(u32, UlString),
}

pub type JsCallAsFunction = unsafe extern "C" fn(
    JsContextRef,
    JsObjectRef,
    JsObjectRef,
    usize,
    *const JsValueRef,
    *mut JsValueRef,
) -> JsValueRef;
