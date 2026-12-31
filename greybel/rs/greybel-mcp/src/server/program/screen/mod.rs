mod frame_recorder;
mod terminal_text;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

pub use frame_recorder::FrameRecorder;
use greybel_io::{PrintOptions, Stdout, TerminalUpdate, TextScreen};
use greybel_terminal_extension::TransactionResult;
use greyhack_terminal_text::LineSplitRule;
pub use terminal_text::{ScreenPosition, TerminalText};

use super::extension_use::ExtensionUse;
use super::input::ProgramInput;
use super::window::WindowPage;

pub struct ScreenCapture {
    pub text: TerminalText,
    pub frames: FrameRecorder,
    pub extension_use: ExtensionUse,
    pub excess_units: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisibleFrame {
    pub number: usize,
    pub time: Duration,
}

impl ScreenCapture {
    pub fn new(split_rule: LineSplitRule) -> Self {
        Self {
            text: TerminalText::new(split_rule),
            frames: FrameRecorder::new(),
            extension_use: ExtensionUse::default(),
            excess_units: 0,
        }
    }

    pub fn find_visible_frame(&self) -> Option<VisibleFrame> {
        let (number, frame) = self.frames.find_latest_game_frame()?;

        (frame.rich_lines == self.text.rich.lines()).then(|| VisibleFrame {
            number,
            time: self.frames.duration_since_start(),
        })
    }

    pub fn print(&mut self, text: &str, original: Option<&str>, options: PrintOptions) {
        let original = original.unwrap_or(text);
        let frame = self.frames.open_frame_mut();

        frame.add_print(original, options);

        if self.text.rich.is_extension_active() && TextScreen::has_command_lines(original) {
            frame.has_command_lines = true;
            frame.show_count += self.extension_use.record_text(original);
        }

        let failures = self.text.print(text, options);

        self.extension_use.record_model_failures(failures);
    }

    pub fn print_echo(&mut self, text: &str) {
        let failures = self.text.print_echo(text);

        self.extension_use.record_model_failures(failures);
    }

    fn add_excess_units(&mut self, excess_units: usize) {
        self.excess_units += excess_units;
        self.frames.open_frame_mut().excess_units += excess_units;
    }

    fn end_update(&mut self, update: &TerminalUpdate) {
        let frame = self.frames.record(update, &self.text);

        if frame.excess_units > 0 && frame.has_command_lines {
            self.extension_use.overfull_update_count += 1;
        }
    }
}

pub struct ScreenStdout {
    pub screen: Rc<RefCell<ScreenCapture>>,
    pub input: Rc<ProgramInput>,
    pub window: Rc<WindowPage>,
    /// Grey Hack reports the scene frames it shows, so the terminal's own model doesn't start the key clock.
    pub is_game: bool,
}

impl ScreenStdout {
    fn start_clock_on_output(&self) {
        self.input
            .start_clock_on_output(|| self.screen.borrow().text.clock_text());
        self.window
            .observe_output(|| self.screen.borrow().text.clock_text());
    }
}

impl Stdout for ScreenStdout {
    fn print(&self, text: &str, options: PrintOptions) {
        self.screen.borrow_mut().print(text, None, options);
    }

    fn print_revision(&self, text: &str, original: &str, options: PrintOptions) {
        self.screen
            .borrow_mut()
            .print(text, Some(original), options);
    }

    fn report_output_limit(&self, excess_units: usize) {
        self.screen.borrow_mut().add_excess_units(excess_units);
    }

    fn report_transaction(&self, result: &TransactionResult) {
        self.screen
            .borrow_mut()
            .extension_use
            .command_log
            .record_transaction(result);
    }

    fn flush(&self) {
        self.start_clock_on_output();
    }

    fn end_update(&self, update: TerminalUpdate) {
        self.screen.borrow_mut().end_update(&update);
        self.start_clock_on_output();

        let has_scene_frame = match &update.game_frame {
            Some(game_frame) => game_frame.show_count.is_some_and(|count| count > 0),
            None => !self.is_game && self.screen.borrow().text.has_scene_frame(),
        };

        if has_scene_frame {
            self.input.start_clock_on_scene();
            self.window.observe_scene();
        }
    }

    fn clear(&self) {
        self.screen.borrow_mut().text.clear();
    }
}
