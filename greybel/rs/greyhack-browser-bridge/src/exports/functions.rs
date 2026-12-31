#![allow(unsafe_code)]

use std::path::Path;
use std::sync::Mutex;

use super::types::{BrowserEvent, BrowserFrame, BrowserFrameStatus, BrowserStartStatus};
use crate::bridge::{Bridge, EVENTS, Event, FrameCopy, LogLevel, StartError};
use crate::protocol::bridge::{KeyAction, MouseAction, MouseButton, ScrollUnit};
use crate::renderer::RendererExit;

static CURRENT_EVENT: Mutex<Option<Event>> = Mutex::new(None);

/// # Safety
/// `data` points to `length` readable bytes, or `length` is 0.
unsafe fn read_text<'a>(data: *const u8, length: usize) -> Option<&'a str> {
    if length == 0 {
        return Some("");
    }

    if data.is_null() {
        return None;
    }

    // SAFETY: guaranteed by the caller.
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(data, length) }).ok()
}

/// # Safety
/// `folder` points to `folder_length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_start(
    folder: *const u8,
    folder_length: usize,
) -> BrowserStartStatus {
    // SAFETY: guaranteed by the caller.
    let Some(folder) =
        (unsafe { read_text(folder, folder_length) }).filter(|folder| !folder.is_empty())
    else {
        return BrowserStartStatus::InvalidFolder;
    };

    match Bridge::start(Path::new(folder)) {
        Ok(()) => BrowserStartStatus::Success,
        Err(StartError::Active) => BrowserStartStatus::AlreadyActive,
        Err(error) => {
            EVENTS.log(LogLevel::Error, error.to_string());

            match error.renderer_exit() {
                Some(RendererExit::Library) => BrowserStartStatus::LibraryFailure,
                Some(RendererExit::Renderer) => BrowserStartStatus::RendererFailure,
                Some(RendererExit::Sandbox) => BrowserStartStatus::SandboxFailure,
                _ => BrowserStartStatus::ProcessFailure,
            }
        }
    }
}

/// Kills the renderer if it does not exit within the stop timeout.
#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_stop() {
    Bridge::stop();
}

#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_is_active() -> bool {
    Bridge::is_active()
}

/// Makes `<img src="id.imgsrc">` show an image: `pixels` are premultiplied BGRA rows from the top down,
/// `width * 4` bytes each. The pixels are copied, and every later renderer receives the image too.
///
/// # Safety
/// `id` points to `id_length` bytes and `pixels` to `width * height * 4` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_register_image(
    id: *const u8,
    id_length: usize,
    pixels: *const u8,
    width: u32,
    height: u32,
) -> bool {
    // SAFETY: guaranteed by the caller.
    let Some(id) = (unsafe { read_text(id, id_length) }).filter(|id| !id.is_empty()) else {
        return false;
    };
    let length = width as usize * height as usize * 4;

    if pixels.is_null() || length == 0 {
        return false;
    }

    // SAFETY: guaranteed by the caller.
    let pixels = unsafe { std::slice::from_raw_parts(pixels, length) }.to_vec();

    Bridge::register_image(id, width, height, pixels);

    true
}

/// Creates a view; returns 0 if the browser is not active. Each load of the view runs `bootstrap` before the page's
/// scripts: a function expression that receives `send(name, argument)`, which reports a command event. Page scripts
/// get no reference to `send`.
///
/// # Safety
/// `bootstrap` points to `bootstrap_length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_view_create(
    width: u32,
    height: u32,
    bootstrap: *const u8,
    bootstrap_length: usize,
) -> u32 {
    // SAFETY: guaranteed by the caller.
    let Some(bootstrap) = (unsafe { read_text(bootstrap, bootstrap_length) }) else {
        return 0;
    };

    Bridge::create_view(width, height, bootstrap).unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_view_destroy(view: u32) {
    Bridge::destroy_view(view);
}

/// Loads `html` with a request policy that blocks every network request.
///
/// # Safety
/// `html` points to `html_length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_view_load_html(
    view: u32,
    html: *const u8,
    html_length: usize,
) {
    // SAFETY: guaranteed by the caller.
    if let Some(html) = unsafe { read_text(html, html_length) } {
        Bridge::load_html(view, html);
    }
}

/// Runs once the page's DOM is ready.
///
/// # Safety
/// `script` points to `script_length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_view_evaluate_script(
    view: u32,
    script: *const u8,
    script_length: usize,
) {
    // SAFETY: guaranteed by the caller.
    if let Some(script) = unsafe { read_text(script, script_length) } {
        Bridge::evaluate_script(view, script);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_view_resize(view: u32, width: u32, height: u32) {
    Bridge::resize(view, width, height);
}

/// `action` is a [`super::BrowserMouseAction`] and `button` a [`super::BrowserMouseButton`]; positions are pixels
/// from the top left.
#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_view_mouse_event(
    view: u32,
    action: u32,
    x: i32,
    y: i32,
    button: u32,
) {
    let action = match action {
        0 => MouseAction::Move,
        1 => MouseAction::Press,
        2 => MouseAction::Release,
        _ => return,
    };
    let button = match button {
        1 => MouseButton::Left,
        2 => MouseButton::Middle,
        3 => MouseButton::Right,
        _ => MouseButton::None,
    };

    Bridge::fire_mouse(view, action, x, y, button);
}

/// `unit` is a [`super::BrowserScrollUnit`]; `x` and `y` are the pointer's position.
#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_view_scroll_event(
    view: u32,
    unit: u32,
    delta_x: i32,
    delta_y: i32,
    x: i32,
    y: i32,
) {
    let unit = match unit {
        0 => ScrollUnit::Pixel,
        1 => ScrollUnit::Page,
        _ => return,
    };

    Bridge::fire_scroll(view, unit, delta_x, delta_y, x, y);
}

/// `action` is a [`super::BrowserKeyAction`], `modifiers` a combination of [`super::BrowserKeyModifier`] bits and
/// `character` the Unicode scalar of a [`super::BrowserKeyAction::Character`] event. A paste during the event reads
/// `clipboard`, if `clipboard` is not null; pages read no clipboard otherwise. `write_operation` is nonzero for one
/// authorized Copy or Cut operation.
///
/// # Safety
/// `clipboard` is null or points to `clipboard_length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_view_key_event(
    view: u32,
    action: u32,
    virtual_key_code: i32,
    modifiers: u32,
    character: u32,
    clipboard: *const u8,
    clipboard_length: usize,
    write_operation: u64,
) {
    let action = match action {
        0 => KeyAction::Down,
        1 => KeyAction::Up,
        2 => KeyAction::RawDown,
        3 => match char::from_u32(character) {
            Some(character) => KeyAction::Character(character),
            None => return,
        },
        _ => return,
    };
    let clipboard = if clipboard.is_null() {
        None
    } else {
        // SAFETY: guaranteed by the caller.
        let Some(clipboard) = (unsafe { read_text(clipboard, clipboard_length) }) else {
            return;
        };

        Some(clipboard.to_owned())
    };

    Bridge::fire_key(
        view,
        action,
        virtual_key_code,
        modifiers,
        clipboard,
        (write_operation != 0).then_some(write_operation),
    );
}

#[unsafe(no_mangle)]
pub extern "C" fn greyhack_browser_view_set_focus(view: u32, focus: bool) {
    Bridge::set_focus(view, focus);
}

/// Copies the view's newest frame into `destination`, an image of `width` by `height` pixels in [`BrowserFrame`]'s
/// layout, if it changed since the last copy and has that size. Writes the frame's size to `frame` in any case.
///
/// # Safety
/// `destination` points to `width * height * 4` writable bytes and `frame` to a writable [`BrowserFrame`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_view_copy_frame(
    view: u32,
    destination: *mut u8,
    width: u32,
    height: u32,
    frame: *mut BrowserFrame,
) -> BrowserFrameStatus {
    let length = width as usize * height as usize * 4;
    let destination: &mut [u8] = if destination.is_null() || length == 0 {
        &mut []
    } else {
        // SAFETY: guaranteed by the caller.
        unsafe { std::slice::from_raw_parts_mut(destination, length) }
    };
    let (copy, frame_width, frame_height) = Bridge::copy_frame(view, destination, width, height);

    if !frame.is_null() {
        // SAFETY: guaranteed by the caller.
        unsafe {
            frame.write(BrowserFrame {
                width: frame_width,
                height: frame_height,
            });
        };
    }

    match copy {
        FrameCopy::NoNewFrame => BrowserFrameStatus::NoNewFrame,
        FrameCopy::NewFrame => BrowserFrameStatus::NewFrame,
        FrameCopy::SizeMismatch => BrowserFrameStatus::SizeMismatch,
        FrameCopy::UnknownView => BrowserFrameStatus::UnknownView,
    }
}

/// Writes the oldest unread event to `event`; false if there is none. Its text stays valid until the next call.
///
/// # Safety
/// `event` points to a writable [`BrowserEvent`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn greyhack_browser_next_event(event: *mut BrowserEvent) -> bool {
    let mut current = CURRENT_EVENT
        .lock()
        .unwrap_or_else(|error| error.into_inner());

    *current = EVENTS.pop();

    let Some(next) = current.as_ref() else {
        return false;
    };

    if !event.is_null() {
        // SAFETY: guaranteed by the caller; the text lives in `CURRENT_EVENT` until the next call.
        unsafe { event.write(BrowserEvent::from_event(next)) };
    }

    true
}
