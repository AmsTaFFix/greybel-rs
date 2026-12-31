#![allow(unsafe_code)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::ptr;

use super::assets::AssetFolder;
use super::clipboard::PageClipboard;
use super::file_system::PluginFileSystem;
use super::input::InputDispatch;
use super::logger::RendererLogger;
use super::outbox::Outbox;
use super::page::Page;
use super::ultralight::text::OwnedString;
#[allow(clippy::wildcard_imports)]
use super::ultralight::types::*;
use super::ultralight::{Functions, Ultralight};
use crate::protocol::renderer::{
    Frame, KeyAction, LogLevel, MouseAction, MouseButton, RendererNotification, ScrollUnit,
};

/// Ultralight's renderer, views and images, all owned by the thread that creates the engine.
pub struct Engine {
    functions: &'static Functions,
    renderer: UlRenderer,
    /// A session without disk storage.
    session: UlSession,
    pages: HashMap<u32, Box<Page>>,
    images: HashMap<String, (UlBitmap, UlImageSource)>,
}

impl Engine {
    pub fn create(ultralight: &'static Ultralight, folder: PathBuf) -> Option<Self> {
        let functions = &ultralight.functions;

        PluginFileSystem::register(functions, AssetFolder::new(folder));
        PageClipboard::register(functions);
        RendererLogger::register(functions);

        // SAFETY: the renderer copies the config.
        unsafe {
            (functions.enable_platform_font_loader)();

            let config = (functions.create_config)();
            let prefix = OwnedString::new(functions, &format!("{}/", AssetFolder::RESOURCES));
            let cache = OwnedString::new(functions, &Self::cache_folder().to_string_lossy());

            (functions.config_set_resource_path_prefix)(config, prefix.handle);
            (functions.config_set_cache_path)(config, cache.handle);

            let renderer = (functions.create_renderer)(config);

            (functions.destroy_config)(config);

            if renderer.is_null() {
                return None;
            }

            let name = OwnedString::new(functions, "greyhack-browser");
            let session = (functions.create_session)(renderer, false, name.handle);

            Some(Self {
                functions,
                renderer,
                session,
                pages: HashMap::new(),
                images: HashMap::new(),
            })
        }
    }

    /// Folder of Ultralight's default session, which Ultralight creates with the renderer though no view uses it.
    pub fn cache_folder() -> PathBuf {
        std::env::temp_dir().join("greyhack-browser")
    }

    pub fn has_views(&self) -> bool {
        !self.pages.is_empty()
    }

    pub fn handle(&mut self, notification: RendererNotification) {
        let functions = self.functions;

        match notification {
            RendererNotification::CreateView(message) => {
                self.create_view(
                    message.view,
                    message.width,
                    message.height,
                    &message.bootstrap,
                );
            }
            RendererNotification::DestroyView(message) => self.destroy_view(message.view),
            RendererNotification::LoadHtml(message) => {
                if let Some(page) = self.pages.get(&message.view) {
                    page.load_html(functions, &message.html);
                }
            }
            RendererNotification::EvaluateScript(message) => {
                if let Some(page) = self.pages.get(&message.view) {
                    page.evaluate_script(functions, message.script.into_owned());
                }
            }
            RendererNotification::Resize(message) => {
                if let Some(page) = self.pages.get(&message.view) {
                    // SAFETY: the view is alive.
                    unsafe {
                        (functions.view_resize)(
                            page.view,
                            message.width.max(1),
                            message.height.max(1),
                        );
                    }
                }
            }
            RendererNotification::Mouse(message) => {
                self.fire_mouse(
                    message.view,
                    message.action,
                    message.x,
                    message.y,
                    message.button,
                );
            }
            RendererNotification::Scroll(message) => self.fire_scroll(
                message.view,
                message.unit,
                message.delta_x,
                message.delta_y,
                message.x,
                message.y,
            ),
            RendererNotification::Key(message) => self.fire_key(
                message.view,
                message.action,
                message.virtual_key_code,
                message.modifiers,
                message.clipboard.map(std::borrow::Cow::into_owned),
                message.write_operation,
            ),
            RendererNotification::Focus(message) => {
                if let Some(page) = self.pages.get(&message.view) {
                    // SAFETY: the view is alive.
                    unsafe {
                        if message.focus {
                            (functions.view_focus)(page.view);
                        } else {
                            (functions.view_unfocus)(page.view);
                        }
                    }
                }
            }
            RendererNotification::RegisterImage(message) => {
                self.register_image(
                    message.id.into_owned(),
                    message.width,
                    message.height,
                    &message.pixels,
                );
            }
        }
    }

    fn destroy_view(&mut self, view: u32) {
        if let Some(page) = self.pages.remove(&view) {
            page.destroy(self.functions);
        }
    }

    fn create_view(&mut self, view: u32, width: u32, height: u32, bootstrap: &str) {
        let functions = self.functions;

        if let Some(page) = self.pages.remove(&view) {
            page.destroy(functions);
        }

        // SAFETY: the config is destroyed after the view is created.
        let handle = unsafe {
            let config = (functions.create_view_config)();

            (functions.view_config_set_is_accelerated)(config, false);
            (functions.view_config_set_is_transparent)(config, true);
            (functions.view_config_set_initial_device_scale)(config, 1.0);
            (functions.view_config_set_allow_universal_access_from_file_urls)(config, true);
            (functions.view_config_set_javascript_can_open_windows_automatically)(config, false);

            let handle = (functions.create_view)(
                self.renderer,
                width.max(1),
                height.max(1),
                config,
                self.session,
            );

            (functions.destroy_view_config)(config);

            handle
        };

        if handle.is_null() {
            Outbox::log(
                LogLevel::Error,
                format!("view {view}: Ultralight created no view"),
            );

            return;
        }

        // Ultralight's callbacks store the page's address.
        let page = Box::new(Page::new(view, handle, bootstrap));

        page.listen(functions);
        self.pages.insert(view, page);
    }

    fn fire_mouse(&self, view: u32, action: MouseAction, x: i32, y: i32, button: MouseButton) {
        let Some(page) = self.pages.get(&view) else {
            return;
        };
        let action = match action {
            MouseAction::Move => mouse_event_type::MOVE,
            MouseAction::Press => mouse_event_type::DOWN,
            MouseAction::Release => mouse_event_type::UP,
        };
        let button = match button {
            MouseButton::None => mouse_button::NONE,
            MouseButton::Left => mouse_button::LEFT,
            MouseButton::Middle => mouse_button::MIDDLE,
            MouseButton::Right => mouse_button::RIGHT,
        };

        // SAFETY: the event is destroyed after it is fired at a live view.
        InputDispatch::run(view, None, None, || unsafe {
            let event = (self.functions.create_mouse_event)(action, x, y, button);

            (self.functions.view_fire_mouse_event)(page.view, event);
            (self.functions.destroy_mouse_event)(event);
        });
    }

    fn fire_scroll(&self, view: u32, unit: ScrollUnit, delta_x: i32, delta_y: i32, x: i32, y: i32) {
        let Some(page) = self.pages.get(&view) else {
            return;
        };
        let unit = match unit {
            ScrollUnit::Pixel => scroll_event_type::BY_PIXEL,
            ScrollUnit::Page => scroll_event_type::BY_PAGE,
        };

        // SAFETY: the event is destroyed after it is fired at a live view.
        unsafe {
            let event = (self.functions.create_scroll_event)(unit, delta_x, delta_y, x, y);

            (self.functions.view_fire_scroll_event)(page.view, event);
            (self.functions.destroy_scroll_event)(event);
        }
    }

    fn fire_key(
        &self,
        view: u32,
        action: KeyAction,
        virtual_key_code: i32,
        modifiers: u32,
        clipboard: Option<String>,
        write_operation: Option<u64>,
    ) {
        let Some(page) = self.pages.get(&view) else {
            return;
        };
        let functions = self.functions;
        let (action, text) = match action {
            KeyAction::Down => (key_event_type::KEY_DOWN, String::new()),
            KeyAction::Up => (key_event_type::KEY_UP, String::new()),
            KeyAction::RawDown => (key_event_type::RAW_KEY_DOWN, String::new()),
            KeyAction::Character(character) => (key_event_type::CHAR, character.to_string()),
        };
        let text = OwnedString::new(functions, &text);

        // SAFETY: the event is destroyed after it is fired at a live view.
        InputDispatch::run(view, clipboard, write_operation, || unsafe {
            let event = (functions.create_key_event)(
                action,
                modifiers,
                virtual_key_code,
                0,
                text.handle,
                text.handle,
                false,
                false,
                false,
            );

            (functions.view_fire_key_event)(page.view, event);
            (functions.destroy_key_event)(event);
        });
    }

    fn register_image(&mut self, id: String, width: u32, height: u32, pixels: &[u8]) {
        let functions = self.functions;
        let row_length = width as usize * 4;

        if pixels.len() < row_length * height as usize {
            Outbox::log(
                LogLevel::Error,
                format!("image {id}: fewer pixels than {width}x{height}"),
            );

            return;
        }

        // SAFETY: the bitmap has `height` rows of at least `row_length` bytes; the bitmap and image source live
        // until an image with the same id replaces them.
        unsafe {
            let bitmap = (functions.create_bitmap)(width, height, BITMAP_FORMAT_BGRA8_UNORM_SRGB);

            if bitmap.is_null() {
                Outbox::log(
                    LogLevel::Error,
                    format!("image {id}: Ultralight created no bitmap"),
                );

                return;
            }

            let stride = (functions.bitmap_get_row_bytes)(bitmap) as usize;
            let target = (functions.bitmap_lock_pixels)(bitmap).cast::<u8>();

            for (row, source) in pixels
                .chunks_exact(row_length)
                .take(height as usize)
                .enumerate()
            {
                ptr::copy_nonoverlapping(source.as_ptr(), target.add(row * stride), row_length);
            }

            (functions.bitmap_unlock_pixels)(bitmap);

            let image_source = (functions.create_image_source_from_bitmap)(bitmap);
            let name = OwnedString::new(functions, &id);

            (functions.image_source_provider_add_image_source)(name.handle, image_source);

            if let Some((bitmap, image_source)) = self.images.insert(id, (bitmap, image_source)) {
                (functions.destroy_image_source)(image_source);
                (functions.destroy_bitmap)(bitmap);
            }
        }
    }

    pub fn render(&self) {
        let functions = self.functions;

        // SAFETY: the renderer is alive.
        unsafe {
            (functions.update)(self.renderer);
            (functions.refresh_display)(self.renderer, 0);
            (functions.render)(self.renderer);
        }

        for page in self.pages.values() {
            self.capture(page);
        }
    }

    /// Queues a changed view's image in Unity's layout: rows from the bottom up, without padding.
    fn capture(&self, page: &Page) {
        let functions = self.functions;

        // SAFETY: the surface belongs to a live view and its pixels are read while locked.
        unsafe {
            let surface = (functions.view_get_surface)(page.view);

            if surface.is_null() || (functions.surface_get_dirty_bounds)(surface).is_empty() {
                return;
            }

            let width = (functions.surface_get_width)(surface);
            let height = (functions.surface_get_height)(surface);
            let row_length = (functions.surface_get_row_bytes)(surface) as usize;
            let tight_row_length = width as usize * 4;
            let pixels = (functions.surface_lock_pixels)(surface).cast::<u8>();

            if !pixels.is_null() && row_length >= tight_row_length {
                let pixels = std::slice::from_raw_parts(pixels, row_length * height as usize);
                let mut frame = Vec::with_capacity(tight_row_length * height as usize);

                for row in (0..height as usize).rev() {
                    let start = row * row_length;

                    frame.extend_from_slice(&pixels[start..start + tight_row_length]);
                }

                Outbox::push(Frame {
                    view: page.id,
                    width,
                    height,
                    pixels: frame.into(),
                });
            }

            (functions.surface_unlock_pixels)(surface);
            (functions.surface_clear_dirty_bounds)(surface);
        }
    }
}
