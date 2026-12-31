use greybel_source_map::SourceMap;

use super::kinds::{Command, FileKind};

#[derive(Debug, Clone, PartialEq)]
pub struct FileData {
    pub kind: FileKind,
    pub content: String,
    pub command: Option<Command>,
    pub command_name: String,
    /// Bytes for binary files, UTF-16 code units for text.
    pub size: u64,
    pub allow_import: bool,
    pub encrypt_password: String,
    pub source_map: SourceMap,
    pub default_content: bool,
}

impl Default for FileData {
    fn default() -> Self {
        Self {
            kind: FileKind::Text,
            content: String::new(),
            command: None,
            command_name: String::new(),
            size: 0,
            allow_import: false,
            encrypt_password: String::new(),
            source_map: SourceMap::default(),
            default_content: false,
        }
    }
}

impl FileData {
    #[must_use]
    pub fn from_text(content: &str) -> Self {
        let mut data = Self::default();

        data.set_content(content);

        data
    }

    #[must_use]
    pub fn from_binary_size(size: u64) -> Self {
        Self {
            kind: FileKind::Binary,
            size,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn from_command(command: Command, size: u64) -> Self {
        Self {
            command: Some(command),
            command_name: command.name().to_owned(),
            ..Self::from_binary_size(size)
        }
    }

    #[must_use]
    pub fn from_library_size(size: u64) -> Self {
        Self {
            kind: FileKind::Library,
            ..Self::from_binary_size(size)
        }
    }

    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "CacheBinarySize.GetSize truncates weighted doubles like C# (int)"
    )]
    pub fn calculate_binary_size(name: &str, library: bool) -> u64 {
        const MIN: f64 = 110_000.0;
        let span = if library { 650_000.0 } else { 7_100_000.0 } - MIN;
        let weight: f64 = name
            .encode_utf16()
            .zip(1..)
            .map(|(unit, position)| f64::from(unit) * f64::from(position))
            .sum();
        let scaled_size = (MIN + span * ((weight % 1000.0) / 1000.0)) as u64;

        scaled_size + (weight % 10.0) as u64
    }

    pub fn set_content(&mut self, content: &str) {
        content.clone_into(&mut self.content);

        let length = content.encode_utf16().count();

        if !self.is_binary() {
            self.size = length as u64;
        } else if self.kind == FileKind::Program && !self.default_content {
            // The game truncates the unrounded float product: length 2080 gives 1351, not 1352.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss,
                reason = "Archivo.SetContenido truncates the unrounded product of two C# floats to an integral size"
            )]
            {
                let product = f64::from(length as f32) * f64::from(0.65_f32);

                self.size = product.max(1.0) as u64;
            }
        }
    }

    #[must_use]
    pub fn from_script(source: &str) -> Self {
        Self {
            kind: FileKind::Program,
            content: source.to_owned(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn capture(content: &str) -> Self {
        Self {
            content: content.to_owned(),
            ..Self::from_binary_size(content.len() as u64)
        }
    }

    #[must_use]
    pub fn from_binary_source(source: &str) -> Self {
        let mut data = Self::from_script(source);

        data.set_content(source);

        data
    }

    #[must_use]
    pub fn has_encryption(&self) -> bool {
        !self.encrypt_password.is_empty()
    }

    #[must_use]
    pub fn is_executable(&self) -> bool {
        !self.has_encryption() && (!self.command_name.is_empty() || self.kind == FileKind::Program)
    }

    #[must_use]
    pub fn is_binary(&self) -> bool {
        self.kind.is_binary() || self.is_executable() || self.has_encryption()
    }
}
