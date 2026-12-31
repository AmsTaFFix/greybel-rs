mod gui;
mod io;
mod key_repeat;
mod null_io;
mod output_line_table;
pub mod schema;
mod screen;
mod stdin;
mod stdout;
mod stdout_buffer;
mod terminal_extension;
mod text_screen;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod io;
}

pub use gui::{GuiCensor, GuiEvent, GuiEventReport, GuiHost, GuiInbox, NullGui};
pub use io::Io;
pub use key_repeat::KeyRepeat;
pub use null_io::NullIo;
pub use output_line_table::{LineChange, LineCursor, OutputLineTable};
pub use schema::{
    CensorMode, Echo, GameFrame, GameFrameRef, GuiEventDrop, GuiEventKind, GuiOp, GuiOpRef,
    GuiWidget, Key, KeyPollResult, Output, OutputRef, PrintOptions, ReadFailure, Side,
    TerminalUpdate, TerminalUpdateRef,
};
pub use screen::Screen;
pub use stdin::{InputFuture, KeyPoll, Stdin};
pub use stdout::Stdout;
pub use stdout_buffer::{BufferedStdout, DEFAULT_CAPACITY, DEFAULT_INTERVAL};
pub use terminal_extension::TerminalExtension;
pub use text_screen::TextScreen;
