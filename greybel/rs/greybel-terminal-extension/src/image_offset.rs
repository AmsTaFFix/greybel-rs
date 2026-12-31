use crate::{Command, CommandError};

/// Applies `ImageOffset` as printed command lines are read, before transactions collect their commands: an offset
/// shifts the `Image` ids of the next command line, then expires. The message hook reads offsets the same way.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImageOffsetReader {
    next: Option<u32>,
    current: Option<u32>,
}

impl ImageOffsetReader {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            next: None,
            current: None,
        }
    }

    /// Call before the commands of each printed command line, also a line without commands.
    pub const fn start_batch(&mut self) {
        self.current = self.next.take();
    }

    #[must_use]
    pub const fn has_offset(&self) -> bool {
        self.current.is_some()
    }

    /// Returns whether the command goes on to execution; an `ImageOffset` doesn't.
    pub fn read(&mut self, command: &mut Command) -> Result<bool, CommandError> {
        match command {
            Command::ImageOffset { first } => {
                self.next = Some(*first);

                Ok(false)
            }
            Command::Image { image, .. } => {
                if let Some(first) = self.current {
                    *image = image.checked_add(first).ok_or(CommandError::ImageOffset {
                        image: *image,
                        first,
                    })?;
                }

                Ok(true)
            }
            _ => Ok(true),
        }
    }

    pub const fn clear(&mut self) {
        self.next = None;
        self.current = None;
    }
}
