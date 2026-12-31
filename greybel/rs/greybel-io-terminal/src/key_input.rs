/// Between key polls a canonical terminal turns Enter into a line feed, echoes and buffers keys, so canonical mode is off
/// from the first key poll until the next line read. Output processing stays on so printed line feeds still return the
/// cursor. Windows reads console input records, which line input and echo don't apply to.
pub struct KeyInput;

#[cfg(unix)]
mod unix {
    use std::io;
    use std::sync::{Mutex, Once, PoisonError};

    use crossterm::terminal;
    use rustix::termios::{
        self, InputModes, LocalModes, OptionalActions, SpecialCodeIndex, Termios,
    };
    use signal_hook::consts::{SIGINT, SIGQUIT, SIGTERM};
    use signal_hook::iterator::Signals;
    use signal_hook::low_level;

    use super::KeyInput;

    static LINE_MODE: Mutex<Option<Termios>> = Mutex::new(None);
    static SIGNAL_SETUP: Once = Once::new();

    impl KeyInput {
        pub(crate) fn enter() -> io::Result<()> {
            let mut line_mode = LINE_MODE.lock().unwrap_or_else(PoisonError::into_inner);

            if line_mode.is_some() || terminal::is_raw_mode_enabled()? {
                return Ok(());
            }

            let stdin = io::stdin();
            let mode = termios::tcgetattr(&stdin)?;
            let mut key_mode = mode.clone();

            key_mode.input_modes -=
                InputModes::ICRNL | InputModes::INLCR | InputModes::IGNCR | InputModes::IXON;
            key_mode.local_modes -=
                LocalModes::ICANON | LocalModes::ECHO | LocalModes::ECHONL | LocalModes::IEXTEN;
            key_mode.special_codes[SpecialCodeIndex::VMIN] = 1;
            key_mode.special_codes[SpecialCodeIndex::VTIME] = 0;

            Self::exit_on_signal();
            termios::tcsetattr(&stdin, OptionalActions::Now, &key_mode)?;
            *line_mode = Some(mode);

            Ok(())
        }

        pub fn exit() {
            let mut line_mode = LINE_MODE.lock().unwrap_or_else(PoisonError::into_inner);

            if let Some(mode) = line_mode.take() {
                let _ = termios::tcsetattr(io::stdin(), OptionalActions::Now, &mode);
            }
        }

        /// A signal that ends the process skips `Drop`, so a thread restores the mode before the default action.
        fn exit_on_signal() {
            SIGNAL_SETUP.call_once(|| {
                let Ok(mut signals) = Signals::new([SIGINT, SIGQUIT, SIGTERM]) else {
                    return;
                };

                std::thread::spawn(move || {
                    for signal in signals.forever() {
                        Self::exit();

                        let _ = low_level::emulate_default_handler(signal);
                    }
                });
            });
        }
    }
}

#[cfg(not(unix))]
impl KeyInput {
    #[allow(clippy::unnecessary_wraps)]
    pub(crate) fn enter() -> std::io::Result<()> {
        Ok(())
    }

    pub fn exit() {}
}
