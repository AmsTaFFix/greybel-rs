#![allow(unsafe_code)]

use std::path::Path;
use std::time::{Duration, Instant};

use greyhack_browser_bridge::exports::{
    BrowserEvent, BrowserEventKind, BrowserFrame, BrowserFrameStatus, BrowserKeyAction,
    BrowserLoadStage, BrowserMouseAction, BrowserMouseButton, BrowserStartStatus, BrowserText,
    greyhack_browser_next_event, greyhack_browser_register_image, greyhack_browser_start,
    greyhack_browser_stop, greyhack_browser_view_copy_frame, greyhack_browser_view_create,
    greyhack_browser_view_evaluate_script, greyhack_browser_view_key_event,
    greyhack_browser_view_load_html, greyhack_browser_view_mouse_event,
    greyhack_browser_view_set_focus,
};

use super::PluginFolder;

#[derive(Clone, Debug)]
pub struct EventRecord {
    pub kind: BrowserEventKind,
    pub view: u32,
    pub stage: BrowserLoadStage,
    pub name: String,
    pub argument: String,
    pub message: String,
    pub text: String,
    pub is_trusted: bool,
    pub operation: u64,
}

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Frame {
    /// The BGRA pixel `x` from the left and `y` from the top.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let row = (self.height - 1 - y) as usize;
        let start = (row * self.width as usize + x as usize) * 4;

        self.pixels[start..start + 4]
            .try_into()
            .expect("a pixel has four bytes")
    }
}

/// A browser on a plugin folder of the Ultralight SDK from `ULTRALIGHT_SDK` and the renderer; stops on drop.
pub struct Browser {
    folder: PluginFolder,
    pub events: Vec<EventRecord>,
}

const REPORT_BOOTSTRAP: &str =
    "(function (send) { window.report = function (name, value) { send(name, String(value)); }; })";

// The methods take `self` so they only run after `start`.
#[allow(clippy::unused_self)]
impl Browser {
    pub fn start() -> Self {
        let folder = PluginFolder::create_with_ultralight();
        let text = folder.path().to_str().expect("the folder is UTF-8");
        // SAFETY: the text is valid for its length.
        let status = unsafe { greyhack_browser_start(text.as_ptr(), text.len()) };
        let mut browser = Self {
            folder,
            events: Vec::new(),
        };

        browser.poll();
        assert_eq!(status, BrowserStartStatus::Success, "{:?}", browser.events);

        browser
    }

    pub fn folder(&self) -> &Path {
        self.folder.path()
    }

    pub fn create_view(&self, width: u32, height: u32) -> u32 {
        self.create_view_with(width, height, REPORT_BOOTSTRAP)
    }

    pub fn create_view_with(&self, width: u32, height: u32, bootstrap: &str) -> u32 {
        // SAFETY: the text is valid for its length.
        let view = unsafe {
            greyhack_browser_view_create(width, height, bootstrap.as_ptr(), bootstrap.len())
        };

        assert_ne!(view, 0, "the view is created");

        view
    }

    pub fn load_html(&self, view: u32, html: &str) {
        // SAFETY: the text is valid for its length.
        unsafe { greyhack_browser_view_load_html(view, html.as_ptr(), html.len()) };
    }

    pub fn evaluate_script(&self, view: u32, script: &str) {
        // SAFETY: the text is valid for its length.
        unsafe { greyhack_browser_view_evaluate_script(view, script.as_ptr(), script.len()) };
    }

    /// Focuses the view and fires a key's raw down and up events, as the plugin does for a key without text.
    pub fn press_key(&self, view: u32, virtual_key_code: i32, modifiers: u32) {
        self.press_key_event(view, virtual_key_code, modifiers, None, 0);
    }

    /// Like [`Self::press_key`]; a paste during the key reads `clipboard`.
    pub fn press_key_with_clipboard(
        &self,
        view: u32,
        virtual_key_code: i32,
        modifiers: u32,
        clipboard: Option<&str>,
    ) {
        self.press_key_event(view, virtual_key_code, modifiers, clipboard, 0);
    }

    /// Fires a key with a Copy or Cut operation identifier.
    pub fn press_key_with_write_operation(
        &self,
        view: u32,
        virtual_key_code: i32,
        modifiers: u32,
        operation: u64,
    ) {
        self.press_key_event(view, virtual_key_code, modifiers, None, operation);
    }

    fn press_key_event(
        &self,
        view: u32,
        virtual_key_code: i32,
        modifiers: u32,
        clipboard: Option<&str>,
        operation: u64,
    ) {
        greyhack_browser_view_set_focus(view, true);
        fire_key(
            view,
            BrowserKeyAction::RawDown,
            virtual_key_code,
            modifiers,
            0,
            clipboard,
            operation,
        );
        fire_key(
            view,
            BrowserKeyAction::Up,
            virtual_key_code,
            modifiers,
            0,
            None,
            0,
        );
    }

    /// Focuses the view and fires a character event, as the plugin does for text input.
    pub fn type_character(&self, view: u32, character: char) {
        greyhack_browser_view_set_focus(view, true);
        fire_key(
            view,
            BrowserKeyAction::Character,
            0,
            0,
            character as u32,
            None,
            0,
        );
    }

    pub fn click(&self, view: u32, x: i32, y: i32) {
        for action in [
            BrowserMouseAction::Move,
            BrowserMouseAction::Press,
            BrowserMouseAction::Release,
        ] {
            let button = match action {
                BrowserMouseAction::Move => BrowserMouseButton::None,
                _ => BrowserMouseButton::Left,
            };

            greyhack_browser_view_mouse_event(view, action as u32, x, y, button as u32);
        }
    }

    pub fn register_image(&self, id: &str, width: u32, height: u32, pixels: &[u8]) -> bool {
        assert_eq!(pixels.len(), (width * height * 4) as usize);

        // SAFETY: the pointers are valid for the given lengths.
        unsafe {
            greyhack_browser_register_image(id.as_ptr(), id.len(), pixels.as_ptr(), width, height)
        }
    }

    /// Loads `html` and waits for its DOM.
    pub fn show(&mut self, view: u32, html: &str) {
        self.load_html(view, html);
        self.await_load(view, BrowserLoadStage::DomReady);
    }

    pub fn await_load(&mut self, view: u32, stage: BrowserLoadStage) {
        self.await_event(|event| {
            event.kind == BrowserEventKind::Load && event.view == view && event.stage == stage
        });
    }

    /// Reads events until one matches `predicate`; panics after ten seconds.
    pub fn await_event(&mut self, predicate: impl Fn(&EventRecord) -> bool) -> EventRecord {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut start = 0;

        loop {
            self.poll();

            if let Some(event) = self.events[start..].iter().find(|event| predicate(event)) {
                return event.clone();
            }

            start = self.events.len();
            assert!(
                Instant::now() < deadline,
                "no matching event in {:#?}",
                self.events
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn poll_for(&mut self, duration: Duration) {
        let deadline = Instant::now() + duration;

        while Instant::now() < deadline {
            self.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn await_frame(&mut self, view: u32) -> Frame {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut image = Frame {
            width: 0,
            height: 0,
            pixels: Vec::new(),
        };

        Self::copy_frame(view, &mut image);

        loop {
            match Self::copy_frame(view, &mut image) {
                BrowserFrameStatus::NewFrame => return image,
                BrowserFrameStatus::SizeMismatch => {}
                BrowserFrameStatus::UnknownView => panic!("view {view} is unknown"),
                BrowserFrameStatus::NoNewFrame => {
                    assert!(Instant::now() < deadline, "view {view} rendered no frame");
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }
    }

    pub fn commands(&self) -> Vec<(u32, String, String)> {
        self.trusted_commands()
            .into_iter()
            .map(|(view, name, argument, _)| (view, name, argument))
            .collect()
    }

    /// The commands from page scripts, and whether they were sent during input from the bridge.
    pub fn trusted_commands(&self) -> Vec<(u32, String, String, bool)> {
        self.events
            .iter()
            .filter(|event| event.kind == BrowserEventKind::Command)
            .map(|event| {
                (
                    event.view,
                    event.name.clone(),
                    event.argument.clone(),
                    event.is_trusted,
                )
            })
            .collect()
    }

    /// Copies the view's frame into `image`; on a size mismatch, resizes `image` to the frame.
    fn copy_frame(view: u32, image: &mut Frame) -> BrowserFrameStatus {
        let mut size = BrowserFrame {
            width: 0,
            height: 0,
        };
        // SAFETY: the pixels are `width * height * 4` bytes.
        let status = unsafe {
            greyhack_browser_view_copy_frame(
                view,
                image.pixels.as_mut_ptr(),
                image.width,
                image.height,
                &raw mut size,
            )
        };

        if status == BrowserFrameStatus::SizeMismatch {
            image.width = size.width;
            image.height = size.height;
            image
                .pixels
                .resize((size.width * size.height * 4) as usize, 0);
        }

        status
    }

    fn poll(&mut self) {
        let mut event = std::mem::MaybeUninit::<BrowserEvent>::uninit();

        // SAFETY: the event is written before it is read, and its text is copied before the next call.
        while unsafe { greyhack_browser_next_event(event.as_mut_ptr()) } {
            let event = unsafe { event.assume_init_ref() };

            self.events.push(EventRecord {
                kind: event.kind,
                view: event.view,
                stage: event.stage,
                name: read(&event.name),
                argument: read(&event.argument),
                message: read(&event.message),
                text: read(&event.text),
                is_trusted: event.is_trusted,
                operation: event.operation,
            });
        }
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        greyhack_browser_stop();
    }
}

fn fire_key(
    view: u32,
    action: BrowserKeyAction,
    virtual_key_code: i32,
    modifiers: u32,
    character: u32,
    clipboard: Option<&str>,
    operation: u64,
) {
    let (clipboard, clipboard_length) =
        clipboard.map_or((std::ptr::null(), 0), |text| (text.as_ptr(), text.len()));

    // SAFETY: the clipboard text is null or valid for its length.
    unsafe {
        greyhack_browser_view_key_event(
            view,
            action as u32,
            virtual_key_code,
            modifiers,
            character,
            clipboard,
            clipboard_length,
            operation,
        );
    }
}

fn read(text: &BrowserText) -> String {
    if text.length == 0 {
        return String::new();
    }

    // SAFETY: the bridge's text is valid until the next event is read.
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(text.data, text.length) })
        .into_owned()
}
