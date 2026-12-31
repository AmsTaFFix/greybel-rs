use std::rc::Rc;

mod key_input;
mod keyboard;
mod screen;
mod stdin;

pub use key_input::KeyInput;
pub use screen::TerminalScreen;
pub use stdin::TerminalStdin;

pub type TerminalStdout =
    greybel_io::BufferedStdout<TerminalScreen, Rc<dyn duplex_scheduler::Clock>>;
