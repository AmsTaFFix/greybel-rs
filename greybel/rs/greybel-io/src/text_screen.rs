use greybel_terminal_extension::{
    Command, CommandBatch, CommandError, Compression, ImageOffsetReader, SceneModel, TerminalSize,
};

use crate::output_line_table::{LineChange, LineCursor, OutputLineTable};
use crate::schema::{Output, PrintOptions};

const NEW_LINE: char = '\n';

#[derive(Debug, Clone, PartialEq)]
pub struct TextScreen {
    line_table: OutputLineTable,
    scene_model: SceneModel,
    image_offsets: ImageOffsetReader,
    size: Option<TerminalSize>,
    is_scroll_lock_active: bool,
    is_extension_active: bool,
    is_failure_visible: bool,
    hidden_failures: Vec<String>,
}

impl Default for TextScreen {
    fn default() -> Self {
        Self {
            line_table: OutputLineTable::default(),
            scene_model: SceneModel::default(),
            image_offsets: ImageOffsetReader::default(),
            size: None,
            is_scroll_lock_active: false,
            is_extension_active: true,
            is_failure_visible: true,
            hidden_failures: Vec::new(),
        }
    }
}

impl TextScreen {
    const PLACEHOLDER: &str = " ";
    const STATE_COMPRESSION: u8 = 6;

    #[must_use]
    pub fn lines(&self) -> &[String] {
        self.line_table.lines()
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.line_table.text()
    }

    #[must_use]
    pub const fn scene_model(&self) -> &SceneModel {
        &self.scene_model
    }

    #[must_use]
    pub const fn size(&self) -> Option<TerminalSize> {
        self.size
    }

    #[must_use]
    pub const fn is_scroll_lock_active(&self) -> bool {
        self.is_scroll_lock_active
    }

    #[must_use]
    pub const fn is_extension_active(&self) -> bool {
        self.is_extension_active
    }

    /// A vanilla Grey Hack terminal prints command lines as text.
    pub fn set_extension_active(&mut self, is_active: bool) {
        self.is_extension_active = is_active;
    }

    /// Grey Hack shows hook command failures only in its terminal; hidden model failures are available through
    /// [`Self::take_hidden_failures`].
    pub fn set_failure_visible(&mut self, is_visible: bool) {
        self.is_failure_visible = is_visible;
    }

    pub fn take_hidden_failures(&mut self) -> Vec<String> {
        std::mem::take(&mut self.hidden_failures)
    }

    pub fn apply(&mut self, batch: &[Output]) {
        for output in batch {
            match output {
                Output::Print { text, options, .. } => {
                    self.print(text, *options);
                }
                Output::Clear => self.clear(),
            }
        }
    }

    #[must_use]
    pub fn has_commands(batch: &[Output]) -> bool {
        batch.iter().any(
            |output| matches!(output, Output::Print { text, .. } if Self::has_command_lines(text)),
        )
    }

    #[must_use]
    pub fn count_shows(batch: &[Output]) -> usize {
        batch
            .iter()
            .filter_map(|output| match output {
                Output::Print { text, .. } => Some(text),
                Output::Clear => None,
            })
            .flat_map(|text| text.split(NEW_LINE))
            .filter_map(CommandBatch::read_commands)
            .flatten()
            .filter(|command| matches!(command, Ok(Command::Show)))
            .count()
    }

    #[must_use]
    pub fn has_command_lines(text: &str) -> bool {
        text.split(NEW_LINE).any(CommandBatch::is_line)
    }

    pub fn print(&mut self, text: &str, options: PrintOptions) -> Vec<LineChange> {
        let mut changes = Vec::new();

        if !self.is_extension_active || !Self::has_command_lines(text) {
            self.show(
                LineChange::Text {
                    text: text.to_owned(),
                    options,
                },
                &mut changes,
            );

            return changes;
        }

        let mut visible: Vec<String> = Vec::new();
        let mut has_visible_text = false;

        for part in text.split(NEW_LINE) {
            let Some(commands) = CommandBatch::read_commands(part) else {
                visible.push(part.to_owned());
                continue;
            };

            self.image_offsets.start_batch();

            for (index, command) in commands.into_iter().enumerate() {
                let mut command = match command {
                    Ok(command) => command,
                    Err(error) => {
                        self.fail(
                            CommandBatch::describe_read_failure(index, &error),
                            &mut visible,
                        );
                        continue;
                    }
                };

                match self.image_offsets.read(&mut command) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(error) => {
                        self.fail(
                            CommandBatch::describe_failure(index, Some(&command), &error),
                            &mut visible,
                        );
                        continue;
                    }
                }

                if command.is_text_change() && !visible.is_empty() {
                    // Line command indexes include visible text before the command.
                    self.show(
                        Self::create_visible_change(
                            &visible,
                            options.replace && !has_visible_text,
                            true,
                        ),
                        &mut changes,
                    );
                    visible.clear();
                    has_visible_text = true;
                }

                if let Err(error) = self.execute(&command, &mut changes) {
                    self.fail(
                        CommandBatch::describe_failure(index, Some(&command), &error),
                        &mut visible,
                    );
                }
            }
        }

        if !visible.is_empty() || (options.replace && !has_visible_text) {
            self.show(
                Self::create_visible_change(
                    &visible,
                    options.replace && !has_visible_text,
                    options.new_line,
                ),
                &mut changes,
            );
        }

        changes
    }

    fn fail(&mut self, failure: String, visible: &mut Vec<String>) {
        if self.is_failure_visible {
            visible.push(failure);
        } else {
            self.hidden_failures.push(failure);
        }
    }

    fn create_visible_change(visible: &[String], replace: bool, new_line: bool) -> LineChange {
        LineChange::Text {
            text: visible.join("\n"),
            options: PrintOptions { new_line, replace },
        }
    }

    fn show(&mut self, change: LineChange, changes: &mut Vec<LineChange>) {
        self.line_table.apply(&change, str::to_owned);
        changes.push(change);
    }

    fn execute(
        &mut self,
        command: &Command,
        changes: &mut Vec<LineChange>,
    ) -> Result<(), CommandError> {
        match command {
            Command::RemoveLines { count } => self.show(
                LineChange::RemoveLines {
                    count: *count as usize,
                },
                changes,
            ),
            Command::ReplaceLine { index, text } => self.show(
                LineChange::ReplaceLine {
                    index: *index as usize,
                    text: text.clone(),
                },
                changes,
            ),
            Command::ScrollLock { is_locked } => self.is_scroll_lock_active = *is_locked,
            Command::Resize { width, height } => {
                self.size = Some(TerminalSize::new(*width, *height));
            }
            command => return self.scene_model.apply(command),
        }

        Ok(())
    }

    /// Serializes screen state, using `ReplaceLine` for text that printing cannot reproduce.
    #[must_use]
    pub fn to_output(&self) -> Vec<Output> {
        let mut commands = self.scene_model.to_commands();

        if let Some(size) = self.size {
            commands.push(Command::Resize {
                width: size.width,
                height: size.height,
            });
        }

        if self.is_scroll_lock_active {
            commands.push(Command::ScrollLock { is_locked: true });
        }

        let mut output = Vec::new();

        Self::write_commands(&commands, &mut output);

        let mut lines = self.line_table.lines().to_vec();
        let cursor = self.line_table.cursor();
        let count = match cursor {
            LineCursor::Blank => 0,
            LineCursor::InLine => lines.len(),
            LineCursor::BelowLine => lines.len() - 1,
        };
        let mut replacements = Vec::new();

        for (index, line) in lines[..count].iter_mut().enumerate() {
            let is_last = index + 1 == count;

            if line.contains(NEW_LINE)
                || CommandBatch::is_line(line)
                || (is_last && line.is_empty() && cursor == LineCursor::InLine)
            {
                replacements.push(Command::ReplaceLine {
                    index: u32::try_from(count - 1 - index).unwrap_or(u32::MAX),
                    text: std::mem::replace(line, Self::PLACEHOLDER.to_owned()),
                });
            }
        }

        match cursor {
            LineCursor::Blank => {}
            LineCursor::InLine => output.push(Output::Print {
                text: lines.join("\n"),
                options: PrintOptions::OPEN_LINE,
                original: None,
            }),
            LineCursor::BelowLine => output.push(Output::Print {
                text: lines[..count].join("\n"),
                options: PrintOptions::default(),
                original: None,
            }),
        }

        Self::write_commands(&replacements, &mut output);

        output
    }

    fn write_commands(commands: &[Command], output: &mut Vec<Output>) {
        if commands.is_empty() {
            return;
        }

        output.push(Output::Print {
            text: CommandBatch::new()
                .with_compression(Compression::Deflate {
                    level: Self::STATE_COMPRESSION,
                })
                .write(commands),
            options: PrintOptions::OPEN_LINE,
            original: None,
        });
    }

    pub fn clear(&mut self) {
        self.line_table.clear();
    }

    pub fn remove_lines_over(&mut self, limit: usize) -> usize {
        self.line_table.remove_lines_over(limit)
    }
}
