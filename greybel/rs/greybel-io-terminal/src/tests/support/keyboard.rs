use crossterm::event::KeyEventState;

use super::super::*;

pub fn create_event(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> KeyEvent {
    KeyEvent {
        code,
        modifiers,
        kind,
        state: KeyEventState::NONE,
    }
}

pub fn map_key(code: KeyCode) -> Option<Key> {
    match Press::from_event(create_event(code, KeyModifiers::NONE, KeyEventKind::Press)) {
        Some(Press::Key(key)) => Some(key),
        _ => None,
    }
}
