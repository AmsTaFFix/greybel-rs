use std::rc::Rc;
use std::time::Duration;

use greybel_io::{Key, Side, Stdin};
use greyhack_message_hook_client::{Context, TerminalKeyState};

pub(super) trait GameKey {
    fn to_game_name(self) -> String;
}

/// Grey Hack's `poll_input` receives the latest key name on a change and "" on release (`Terminal.UpdatePollInput`
/// and `ResetPollInput`). Repeat a key every `REPEAT_INTERVAL` because the game drops input before terminal
/// registration. With key capture, send every press and all active keys. Until capture starts, send an empty probe
/// every `PROBE_INTERVAL`.
pub(super) struct PollKeyRelay {
    current: String,
    active_keys: Vec<String>,
    repeat_keys: Option<Vec<String>>,
    time_since_send: Duration,
    time_since_probe: Duration,
    can_capture_keys: bool,
    has_key_capture: bool,
}

impl PollKeyRelay {
    pub const INTERVAL: Duration = Duration::from_millis(20);
    const PROBE_INTERVAL: Duration = Duration::from_millis(100);
    const REPEAT_INTERVAL: Duration = Duration::from_millis(250);

    pub const fn new(can_capture_keys: bool) -> Self {
        Self {
            current: String::new(),
            active_keys: Vec::new(),
            repeat_keys: None,
            time_since_send: Duration::ZERO,
            time_since_probe: Duration::ZERO,
            can_capture_keys,
            has_key_capture: false,
        }
    }

    pub const fn set_key_capture(&mut self, has_key_capture: bool) {
        self.has_key_capture = has_key_capture;
    }

    pub async fn relay(&mut self, stdin: &Rc<dyn Stdin>, context: &Context) {
        let mut keys = if self.has_key_capture {
            let poll = stdin.try_read_keys("").await.unwrap_or_default();
            let names = |keys: Vec<Key>| {
                keys.into_iter()
                    .filter_map(Self::create_poll_name)
                    .collect()
            };

            TerminalKeyState {
                poll_input: poll
                    .key
                    .and_then(Self::create_poll_name)
                    .unwrap_or_default(),
                has_key_state: true,
                presses: names(poll.presses),
                active_keys: names(poll.active_keys),
                repeat_keys: poll.repeat_keys.map(names),
                release_delays: poll
                    .release_delays
                    .into_iter()
                    .filter_map(|(key, delay)| {
                        Some((
                            Self::create_poll_name(key)?,
                            i32::try_from(delay.as_millis()).unwrap_or(i32::MAX),
                        ))
                    })
                    .collect(),
                ..TerminalKeyState::default()
            }
        } else {
            TerminalKeyState {
                poll_input: stdin
                    .try_read_key("")
                    .await
                    .ok()
                    .flatten()
                    .and_then(Self::create_poll_name)
                    .unwrap_or_default(),
                ..TerminalKeyState::default()
            }
        };

        self.time_since_send += Self::INTERVAL;
        self.time_since_probe += Self::INTERVAL;

        let is_repeat =
            !keys.poll_input.is_empty() && self.time_since_send >= Self::REPEAT_INTERVAL;

        keys.has_poll_input = keys.poll_input != self.current || is_repeat;

        let is_key_change = keys.has_key_state
            && (!keys.presses.is_empty()
                || keys.active_keys != self.active_keys
                || keys.repeat_keys != self.repeat_keys);

        let is_probe = self.can_capture_keys
            && !self.has_key_capture
            && self.time_since_probe >= Self::PROBE_INTERVAL;

        if !keys.has_poll_input && !is_key_change && !is_probe {
            return;
        }

        let _ = context.send_keys(&keys).await;

        self.time_since_probe = Duration::ZERO;

        if keys.has_poll_input {
            self.current = std::mem::take(&mut keys.poll_input);
            self.time_since_send = Duration::ZERO;
        }

        if keys.has_key_state {
            self.active_keys = keys.active_keys;
            self.repeat_keys = keys.repeat_keys;
        }
    }

    /// As `Terminal.GetPollInput` names keys: modifier keys are never sent, Enter is "Enter".
    fn create_poll_name(key: Key) -> Option<String> {
        match key {
            Key::Shift(_) | Key::Control(_) | Key::Alt(_) => None,
            Key::Enter => Some("Enter".to_owned()),
            key => Some(key.to_game_name()),
        }
    }
}

impl GameKey for Key {
    fn to_game_name(self) -> String {
        let name = match self {
            Key::Char(char) => return char.to_string(),
            Key::Enter => "",
            Key::Escape => "Escape",
            Key::Tab => "Tab",
            Key::Backspace => "Backspace",
            Key::Delete => "Delete",
            Key::Insert => "Insert",
            Key::Home => "Home",
            Key::End => "End",
            Key::PageUp => "PageUp",
            Key::PageDown => "PageDown",
            Key::Up => "UpArrow",
            Key::Down => "DownArrow",
            Key::Left => "LeftArrow",
            Key::Right => "RightArrow",
            Key::F(number) => return format!("F{number}"),
            Key::Shift(side) => return format!("{}Shift", side.to_game_name()),
            Key::Control(side) => return format!("{}Control", side.to_game_name()),
            Key::Alt(side) => return format!("{}Alt", side.to_game_name()),
        };

        name.to_owned()
    }
}

impl GameKey for Side {
    fn to_game_name(self) -> String {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
        }
        .to_owned()
    }
}
