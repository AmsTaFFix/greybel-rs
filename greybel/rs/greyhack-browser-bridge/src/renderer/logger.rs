#![allow(unsafe_code)]

use super::outbox::Outbox;
use super::ultralight::text::read;
use super::ultralight::types::{UlLogger, UlString};
use super::ultralight::{Functions, Ultralight};
use crate::protocol::renderer::LogLevel;

pub struct RendererLogger;

impl RendererLogger {
    pub fn register(functions: &Functions) {
        // SAFETY: the callback matches Ultralight's signature.
        unsafe { (functions.platform_set_logger)(UlLogger { log_message }) }
    }
}

unsafe extern "C" fn log_message(level: u32, message: UlString) {
    let Some(functions) = Ultralight::functions() else {
        return;
    };
    let level = match level {
        0 => LogLevel::Fatal,
        1 => LogLevel::Error,
        2 => LogLevel::Warning,
        3 => LogLevel::Information,
        _ => LogLevel::Debug,
    };

    Outbox::log(level, read(functions, message));
}
