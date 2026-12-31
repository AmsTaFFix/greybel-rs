use std::ffi::{c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use libloading::Library;

#[allow(clippy::wildcard_imports)]
use super::types::*;

/// Ultralight's libraries in load order: each one only links against the ones before it, so loading by full path
/// never makes the system search for a dependency.
const LIBRARY_NAMES: [&str; 4] = ["UltralightCore", "WebCore", "Ultralight", "AppCore"];

static ULTRALIGHT: OnceLock<Ultralight> = OnceLock::new();

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("{path}: {source}")]
    Library {
        path: PathBuf,
        source: libloading::Error,
    },
    #[error("none of Ultralight's libraries exports {0}")]
    Symbol(&'static str),
}

macro_rules! functions {
    ($($name:ident = $symbol:literal: fn($($argument:ty),*) $(-> $output:ty)?;)*) => {
        #[allow(non_snake_case)]
        pub struct Functions {
            $(pub $name: unsafe extern "C" fn($($argument),*) $(-> $output)?,)*
        }

        impl Functions {
            fn resolve(libraries: &[Library]) -> Result<Self, LoadError> {
                Ok(Self {
                    $($name: {
                        let symbol = libraries
                            .iter()
                            .find_map(|library| {
                                // SAFETY: the type matches the declaration in Ultralight's C headers.
                                unsafe {
                                    library
                                        .get::<unsafe extern "C" fn($($argument),*) $(-> $output)?>(
                                            concat!($symbol, "\0").as_bytes(),
                                        )
                                        .ok()
                                }
                            })
                            .ok_or(LoadError::Symbol($symbol))?;
                        *symbol
                    },)*
                })
            }
        }
    };
}

functions! {
    create_config = "ulCreateConfig": fn() -> UlConfig;
    destroy_config = "ulDestroyConfig": fn(UlConfig);
    config_set_resource_path_prefix = "ulConfigSetResourcePathPrefix": fn(UlConfig, UlString);
    config_set_cache_path = "ulConfigSetCachePath": fn(UlConfig, UlString);
    platform_set_file_system = "ulPlatformSetFileSystem": fn(UlFileSystem);
    platform_set_logger = "ulPlatformSetLogger": fn(UlLogger);
    platform_set_clipboard = "ulPlatformSetClipboard": fn(UlClipboard);
    enable_platform_font_loader = "ulEnablePlatformFontLoader": fn();

    create_renderer = "ulCreateRenderer": fn(UlConfig) -> UlRenderer;
    update = "ulUpdate": fn(UlRenderer);
    refresh_display = "ulRefreshDisplay": fn(UlRenderer, u32);
    render = "ulRender": fn(UlRenderer);
    create_session = "ulCreateSession": fn(UlRenderer, bool, UlString) -> UlSession;

    create_view_config = "ulCreateViewConfig": fn() -> UlViewConfig;
    destroy_view_config = "ulDestroyViewConfig": fn(UlViewConfig);
    view_config_set_is_accelerated = "ulViewConfigSetIsAccelerated": fn(UlViewConfig, bool);
    view_config_set_is_transparent = "ulViewConfigSetIsTransparent": fn(UlViewConfig, bool);
    view_config_set_initial_device_scale = "ulViewConfigSetInitialDeviceScale": fn(UlViewConfig, f64);
    view_config_set_allow_universal_access_from_file_urls =
        "ulViewConfigSetAllowUniversalAccessFromFileURLs": fn(UlViewConfig, bool);
    view_config_set_javascript_can_open_windows_automatically =
        "ulViewConfigSetJavaScriptCanOpenWindowsAutomatically": fn(UlViewConfig, bool);

    create_view = "ulCreateView": fn(UlRenderer, u32, u32, UlViewConfig, UlSession) -> UlView;
    destroy_view = "ulDestroyView": fn(UlView);
    view_get_surface = "ulViewGetSurface": fn(UlView) -> UlSurface;
    view_load_html_with_params = "ulViewLoadHTMLWithParams": fn(UlView, UlString, UlString, bool);
    view_resize = "ulViewResize": fn(UlView, u32, u32);
    view_lock_js_context = "ulViewLockJSContext": fn(UlView) -> JsContextRef;
    view_unlock_js_context = "ulViewUnlockJSContext": fn(UlView);
    view_evaluate_script = "ulViewEvaluateScript": fn(UlView, UlString, *mut UlString) -> UlString;
    view_stop = "ulViewStop": fn(UlView);
    view_focus = "ulViewFocus": fn(UlView);
    view_unfocus = "ulViewUnfocus": fn(UlView);
    view_fire_key_event = "ulViewFireKeyEvent": fn(UlView, UlKeyEvent);
    view_fire_mouse_event = "ulViewFireMouseEvent": fn(UlView, UlMouseEvent);
    view_fire_scroll_event = "ulViewFireScrollEvent": fn(UlView, UlScrollEvent);
    view_set_change_cursor_callback = "ulViewSetChangeCursorCallback":
        fn(UlView, UlChangeCursorCallback, *mut c_void, UlUserDataDestroyCallback);
    view_set_add_console_message_callback = "ulViewSetAddConsoleMessageCallback":
        fn(UlView, UlAddConsoleMessageCallback, *mut c_void, UlUserDataDestroyCallback);
    view_set_begin_loading_callback = "ulViewSetBeginLoadingCallback":
        fn(UlView, UlFrameCallback, *mut c_void, UlUserDataDestroyCallback);
    view_set_finish_loading_callback = "ulViewSetFinishLoadingCallback":
        fn(UlView, UlFrameCallback, *mut c_void, UlUserDataDestroyCallback);
    view_set_fail_loading_callback = "ulViewSetFailLoadingCallback":
        fn(UlView, UlLoadFailureCallback, *mut c_void, UlUserDataDestroyCallback);
    view_set_window_object_ready_callback = "ulViewSetWindowObjectReadyCallback":
        fn(UlView, UlFrameCallback, *mut c_void, UlUserDataDestroyCallback);
    view_set_dom_ready_callback = "ulViewSetDOMReadyCallback":
        fn(UlView, UlFrameCallback, *mut c_void, UlUserDataDestroyCallback);
    view_set_create_child_view_callback = "ulViewSetCreateChildViewCallback":
        fn(UlView, UlCreateChildViewCallback, *mut c_void, UlUserDataDestroyCallback);
    view_set_download_request_callback = "ulViewSetDownloadRequestCallback":
        fn(UlView, UlDownloadRequestCallback, *mut c_void, UlUserDataDestroyCallback);

    create_key_event = "ulCreateKeyEvent":
        fn(u32, u32, i32, i32, UlString, UlString, bool, bool, bool) -> UlKeyEvent;
    destroy_key_event = "ulDestroyKeyEvent": fn(UlKeyEvent);
    create_mouse_event = "ulCreateMouseEvent": fn(u32, i32, i32, u32) -> UlMouseEvent;
    destroy_mouse_event = "ulDestroyMouseEvent": fn(UlMouseEvent);
    create_scroll_event = "ulCreateScrollEvent": fn(u32, i32, i32, i32, i32) -> UlScrollEvent;
    destroy_scroll_event = "ulDestroyScrollEvent": fn(UlScrollEvent);

    surface_get_dirty_bounds = "ulSurfaceGetDirtyBounds": fn(UlSurface) -> UlIntRect;
    surface_clear_dirty_bounds = "ulSurfaceClearDirtyBounds": fn(UlSurface);
    surface_lock_pixels = "ulSurfaceLockPixels": fn(UlSurface) -> *mut c_void;
    surface_unlock_pixels = "ulSurfaceUnlockPixels": fn(UlSurface);
    surface_get_width = "ulSurfaceGetWidth": fn(UlSurface) -> u32;
    surface_get_height = "ulSurfaceGetHeight": fn(UlSurface) -> u32;
    surface_get_row_bytes = "ulSurfaceGetRowBytes": fn(UlSurface) -> u32;

    create_bitmap = "ulCreateBitmap": fn(u32, u32, u32) -> UlBitmap;
    destroy_bitmap = "ulDestroyBitmap": fn(UlBitmap);
    bitmap_lock_pixels = "ulBitmapLockPixels": fn(UlBitmap) -> *mut c_void;
    bitmap_unlock_pixels = "ulBitmapUnlockPixels": fn(UlBitmap);
    bitmap_get_row_bytes = "ulBitmapGetRowBytes": fn(UlBitmap) -> u32;
    create_image_source_from_bitmap = "ulCreateImageSourceFromBitmap": fn(UlBitmap) -> UlImageSource;
    destroy_image_source = "ulDestroyImageSource": fn(UlImageSource);
    image_source_provider_add_image_source = "ulImageSourceProviderAddImageSource": fn(UlString, UlImageSource);

    create_buffer_from_copy = "ulCreateBufferFromCopy": fn(*const c_void, usize) -> UlBuffer;
    create_string_utf8 = "ulCreateStringUTF8": fn(*const c_char, usize) -> UlString;
    create_clipboard_data_from_text = "ulCreateClipboardDataFromText": fn(UlString) -> UlClipboardData;
    clipboard_data_get_text = "ulClipboardDataGetText": fn(UlClipboardData, UlString) -> UlString;
    destroy_string = "ulDestroyString": fn(UlString);
    string_get_data = "ulStringGetData": fn(UlString) -> *mut c_char;
    string_get_length = "ulStringGetLength": fn(UlString) -> usize;

    js_string_create_with_utf8_c_string = "JSStringCreateWithUTF8CString": fn(*const c_char) -> JsStringRef;
    js_string_release = "JSStringRelease": fn(JsStringRef);
    js_string_get_maximum_utf8_c_string_size = "JSStringGetMaximumUTF8CStringSize": fn(JsStringRef) -> usize;
    js_string_get_utf8_c_string = "JSStringGetUTF8CString": fn(JsStringRef, *mut c_char, usize) -> usize;
    js_value_to_string_copy = "JSValueToStringCopy": fn(JsContextRef, JsValueRef, *mut JsValueRef) -> JsStringRef;
    js_value_make_null = "JSValueMakeNull": fn(JsContextRef) -> JsValueRef;
    js_evaluate_script = "JSEvaluateScript":
        fn(JsContextRef, JsStringRef, JsObjectRef, JsStringRef, i32, *mut JsValueRef) -> JsValueRef;
    js_value_to_object = "JSValueToObject": fn(JsContextRef, JsValueRef, *mut JsValueRef) -> JsObjectRef;
    js_object_is_function = "JSObjectIsFunction": fn(JsContextRef, JsObjectRef) -> bool;
    js_object_call_as_function = "JSObjectCallAsFunction":
        fn(JsContextRef, JsObjectRef, JsObjectRef, usize, *const JsValueRef, *mut JsValueRef) -> JsValueRef;
    js_object_make_function_with_callback = "JSObjectMakeFunctionWithCallback":
        fn(JsContextRef, JsStringRef, JsCallAsFunction) -> JsObjectRef;
}

/// Ultralight's libraries, loaded once per renderer process.
pub struct Ultralight {
    pub functions: Functions,
    _libraries: Vec<Library>,
}

impl Ultralight {
    pub fn load(folder: &Path) -> Result<&'static Self, LoadError> {
        if let Some(ultralight) = ULTRALIGHT.get() {
            return Ok(ultralight);
        }

        let libraries = LIBRARY_NAMES
            .iter()
            .map(|name| {
                let path = folder.join(libloading::library_filename(name));

                // SAFETY: Ultralight's libraries run no initialization code that depends on the caller.
                unsafe { Library::new(&path) }.map_err(|source| LoadError::Library { path, source })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let functions = Functions::resolve(&libraries)?;

        Ok(ULTRALIGHT.get_or_init(|| Self {
            functions,
            _libraries: libraries,
        }))
    }

    /// For Ultralight's callbacks, which receive no user data.
    pub fn functions() -> Option<&'static Functions> {
        ULTRALIGHT.get().map(|ultralight| &ultralight.functions)
    }
}
