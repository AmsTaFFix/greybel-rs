use std::io;
use std::sync::OnceLock;
use std::time::Duration;

use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, KeyboardEnhancementFlags,
    ModifierKeyCode, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use crossterm::{execute, terminal};
use greybel_io::{Key, Side};

const ENHANCEMENT: KeyboardEnhancementFlags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
    .union(KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES)
    .union(KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS);

pub(crate) enum Press {
    Key(Key),
    Interrupt,
}

#[derive(Default)]
pub(crate) struct Keyboard {
    enhancement_support: OnceLock<bool>,
}

impl Keyboard {
    pub(crate) fn enter_raw_mode(&self) -> io::Result<RawMode> {
        let supports_enhancement = *self
            .enhancement_support
            .get_or_init(|| terminal::supports_keyboard_enhancement().unwrap_or(false));

        RawMode::enter(supports_enhancement)
    }
}

pub(crate) struct RawMode {
    has_enhancement: bool,
}

impl RawMode {
    fn enter(supports_enhancement: bool) -> io::Result<Self> {
        terminal::enable_raw_mode()?;

        let mut mode = Self {
            has_enhancement: false,
        };

        if supports_enhancement {
            execute!(io::stdout(), PushKeyboardEnhancementFlags(ENHANCEMENT))?;
            mode.has_enhancement = true;
        }

        Ok(mode)
    }

    pub(crate) fn read_press() -> io::Result<Press> {
        loop {
            if let Event::Key(event) = event::read()?
                && let Some(press) = Press::from_event(event)
            {
                return Ok(press);
            }
        }
    }

    /// Grey Hack does not queue presses between polls; only the latest press is retained.
    pub(crate) fn poll_latest() -> io::Result<Option<Press>> {
        let mut latest_press = None;

        while event::poll(Duration::ZERO)? {
            if let Event::Key(event) = event::read()?
                && let Some(press) = Press::from_event(event)
            {
                if matches!(press, Press::Interrupt) {
                    return Ok(Some(press));
                }

                latest_press = Some(press);
            }
        }

        Ok(latest_press)
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        if self.has_enhancement {
            let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
        }

        let _ = terminal::disable_raw_mode();
    }
}

impl Press {
    fn from_event(event: KeyEvent) -> Option<Self> {
        if event.kind == KeyEventKind::Release {
            return None;
        }

        let key = match event.code {
            KeyCode::Char('c' | 'C') if event.modifiers.contains(KeyModifiers::CONTROL) => {
                return Some(Self::Interrupt);
            }
            KeyCode::Char(char) => Key::Char(char),
            KeyCode::Enter => Key::Enter,
            KeyCode::Esc => Key::Escape,
            KeyCode::Tab | KeyCode::BackTab => Key::Tab,
            KeyCode::Backspace => Key::Backspace,
            KeyCode::Delete => Key::Delete,
            KeyCode::Insert => Key::Insert,
            KeyCode::Home => Key::Home,
            KeyCode::End => Key::End,
            KeyCode::PageUp => Key::PageUp,
            KeyCode::PageDown => Key::PageDown,
            KeyCode::Up => Key::Up,
            KeyCode::Down => Key::Down,
            KeyCode::Left => Key::Left,
            KeyCode::Right => Key::Right,
            KeyCode::F(number) => Key::F(number),
            KeyCode::Modifier(modifier) => Self::map_modifier(modifier)?,
            _ => return None,
        };

        Some(Self::Key(key))
    }

    fn map_modifier(modifier: ModifierKeyCode) -> Option<Key> {
        Some(match modifier {
            ModifierKeyCode::LeftShift => Key::Shift(Side::Left),
            ModifierKeyCode::RightShift => Key::Shift(Side::Right),
            ModifierKeyCode::LeftControl => Key::Control(Side::Left),
            ModifierKeyCode::RightControl => Key::Control(Side::Right),
            ModifierKeyCode::LeftAlt => Key::Alt(Side::Left),
            ModifierKeyCode::RightAlt => Key::Alt(Side::Right),
            _ => return None,
        })
    }
}

#[cfg(test)]
#[path = "tests/keyboard.rs"]
mod tests;
