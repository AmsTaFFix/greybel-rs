#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;

use super::assets::AssetFolder;
use super::ultralight::text::{create, read};
use super::ultralight::types::{UlBuffer, UlFileSystem, UlString};
use super::ultralight::{Functions, Ultralight};

static ASSETS: OnceLock<AssetFolder> = OnceLock::new();

/// Ultralight's file system: the assets of the plugin folder only.
pub struct PluginFileSystem;

impl PluginFileSystem {
    const UNKNOWN_MIME_TYPE: &str = "application/unknown";

    pub fn register(functions: &Functions, assets: AssetFolder) {
        let _ = ASSETS.set(assets);

        // SAFETY: the callbacks match Ultralight's signatures.
        unsafe {
            (functions.platform_set_file_system)(UlFileSystem {
                file_exists,
                get_file_mime_type: file_mime_type,
                get_file_charset: file_charset,
                open_file,
            });
        }
    }

    fn resolve<T>(
        path: UlString,
        action: impl FnOnce(&AssetFolder, &str) -> Option<T>,
    ) -> Option<T> {
        let functions = Ultralight::functions()?;
        let assets = ASSETS.get()?;

        action(assets, &read(functions, path))
    }
}

unsafe extern "C" fn file_exists(path: UlString) -> bool {
    PluginFileSystem::resolve(path, |assets, path| assets.resolve(path)).is_some()
}

unsafe extern "C" fn file_mime_type(path: UlString) -> UlString {
    let Some(functions) = Ultralight::functions() else {
        return ptr::null_mut();
    };
    let mime_type = PluginFileSystem::resolve(path, |_, path| Some(AssetFolder::mime_type(path)))
        .unwrap_or(PluginFileSystem::UNKNOWN_MIME_TYPE);

    create(functions, mime_type)
}

unsafe extern "C" fn file_charset(_path: UlString) -> UlString {
    Ultralight::functions().map_or(ptr::null_mut(), |functions| create(functions, "utf-8"))
}

unsafe extern "C" fn open_file(path: UlString) -> UlBuffer {
    let (Some(functions), Some(contents)) = (
        Ultralight::functions(),
        PluginFileSystem::resolve(path, AssetFolder::read),
    ) else {
        return ptr::null_mut();
    };

    // SAFETY: Ultralight copies the contents and owns the buffer.
    unsafe {
        (functions.create_buffer_from_copy)(contents.as_ptr().cast::<c_void>(), contents.len())
    }
}
