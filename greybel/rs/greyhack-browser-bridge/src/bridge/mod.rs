#[cfg(windows)]
mod app_container;
mod connection;
mod environment;
mod event;
mod frame;
mod renderer_process;

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use connection::Connection;
use duplex_channel::OutboundMessage;
use duplex_core::Message;
pub use event::{EVENTS, Event, EventQueue, LoadFailure, LoadStage, LogLevel, MessageLevel};
pub use frame::{FrameCopy, FrameTable};
#[cfg(windows)]
pub use renderer_process::AppContainerChild;
pub use renderer_process::RendererProcess;
use typecast_binary::Binary;

use crate::protocol::Delivery;
use crate::protocol::bridge::{
    Bridge as BridgePeer, CreateView, DestroyView, EvaluateScript, Focus, Key, KeyAction, LoadHtml,
    Mouse, MouseAction, MouseButton, RegisterImage, Resize, Scroll, ScrollUnit,
};
use crate::renderer::RendererExit;

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("the browser is already active")]
    Active,
    #[error("the renderer did not start: {0}")]
    Spawn(std::io::Error),
    #[error("the renderer exited while starting, with exit code {0:?}")]
    Exit(Option<i32>),
    #[error("the renderer did not report ready in time")]
    Timeout,
    #[error("the renderer's thread ended: {0}")]
    Thread(duplex_tokio::CallError),
}

impl StartError {
    pub fn renderer_exit(&self) -> Option<RendererExit> {
        match self {
            Self::Exit(Some(code)) => RendererExit::from_code(*code),
            _ => None,
        }
    }
}

struct Image {
    id: String,
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

pub struct Bridge {
    connection: Option<Connection>,
    images: Vec<Image>,
}

static BRIDGE: Mutex<Bridge> = Mutex::new(Bridge {
    connection: None,
    images: Vec::new(),
});
static FRAMES: LazyLock<Arc<FrameTable>> = LazyLock::new(|| Arc::new(FrameTable::new()));
static NEXT_VIEW: AtomicU32 = AtomicU32::new(1);

impl Bridge {
    pub fn start(folder: &Path) -> Result<(), StartError> {
        let mut bridge = Self::lock();

        if bridge
            .connection
            .as_ref()
            .is_some_and(Connection::is_active)
        {
            return Err(StartError::Active);
        }

        bridge.connection = None;
        FRAMES.clear();

        let images = bridge
            .images
            .iter()
            .map(|image| Delivery::new(image.to_message()))
            .collect();

        bridge.connection = Some(Connection::open(folder, Arc::clone(&FRAMES), images)?);

        Ok(())
    }

    pub fn stop() {
        let connection = Self::lock().connection.take();

        if let Some(connection) = connection {
            connection.stop();
        }
    }

    pub fn is_active() -> bool {
        Self::lock()
            .connection
            .as_ref()
            .is_some_and(Connection::is_active)
    }

    pub fn create_view(width: u32, height: u32, bootstrap: &str) -> Option<u32> {
        let view = NEXT_VIEW.fetch_add(1, Ordering::Relaxed);

        FRAMES.insert(view);

        let message = CreateView {
            view,
            width,
            height,
            bootstrap: bootstrap.to_owned().into(),
        };

        if Self::send(message) {
            Some(view)
        } else {
            FRAMES.remove(view);

            None
        }
    }

    pub fn destroy_view(view: u32) {
        FRAMES.remove(view);
        Self::send(DestroyView { view });
    }

    pub fn load_html(view: u32, html: &str) {
        Self::send(LoadHtml {
            view,
            html: html.to_owned().into(),
        });
    }

    pub fn evaluate_script(view: u32, script: &str) {
        Self::send(EvaluateScript {
            view,
            script: script.to_owned().into(),
        });
    }

    pub fn resize(view: u32, width: u32, height: u32) {
        Self::send(Resize {
            view,
            width,
            height,
        });
    }

    pub fn fire_mouse(view: u32, action: MouseAction, x: i32, y: i32, button: MouseButton) {
        Self::send(Mouse {
            view,
            action,
            x,
            y,
            button,
        });
    }

    pub fn fire_scroll(view: u32, unit: ScrollUnit, delta_x: i32, delta_y: i32, x: i32, y: i32) {
        Self::send(Scroll {
            view,
            unit,
            delta_x,
            delta_y,
            x,
            y,
        });
    }

    /// `clipboard` is the text pastes during the event read. `write_operation` authorizes one clipboard write.
    pub fn fire_key(
        view: u32,
        action: KeyAction,
        virtual_key_code: i32,
        modifiers: u32,
        clipboard: Option<String>,
        write_operation: Option<u64>,
    ) {
        Self::send(Key {
            view,
            action,
            virtual_key_code,
            modifiers,
            clipboard: clipboard.map(Into::into),
            write_operation,
        });
    }

    pub fn set_focus(view: u32, focus: bool) {
        Self::send(Focus { view, focus });
    }

    /// Also registers the image with every later renderer.
    pub fn register_image(id: &str, width: u32, height: u32, pixels: Vec<u8>) {
        let image = Image {
            id: id.to_owned(),
            width,
            height,
            pixels,
        };
        let mut bridge = Self::lock();

        if let Some(connection) = &bridge.connection {
            connection.send(Delivery::new(image.to_message()));
        }

        bridge.images.retain(|other| other.id != image.id);
        bridge.images.push(image);
    }

    pub fn copy_frame(
        view: u32,
        destination: &mut [u8],
        width: u32,
        height: u32,
    ) -> (FrameCopy, u32, u32) {
        FRAMES.copy(view, destination, width, height)
    }

    fn send<M>(message: M) -> bool
    where
        M: OutboundMessage<Binary> + Message<Sender = BridgePeer> + Send + 'static,
    {
        Self::lock()
            .connection
            .as_ref()
            .is_some_and(|connection| connection.send(Delivery::new(message)))
    }

    fn lock() -> MutexGuard<'static, Self> {
        BRIDGE.lock().unwrap_or_else(|error| error.into_inner())
    }
}

impl Image {
    fn to_message(&self) -> RegisterImage<'static> {
        RegisterImage {
            id: self.id.clone().into(),
            width: self.width,
            height: self.height,
            pixels: self.pixels.clone().into(),
        }
    }
}
