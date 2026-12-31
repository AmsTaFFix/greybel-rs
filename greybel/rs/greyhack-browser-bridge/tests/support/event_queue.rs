use greyhack_browser_bridge::bridge::{Event, LogLevel};

pub fn log(index: usize) -> Event {
    Event::Log {
        level: LogLevel::Information,
        message: index.to_string(),
    }
}
