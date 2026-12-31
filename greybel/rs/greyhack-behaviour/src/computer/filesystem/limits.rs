use crate::base::refusal::{NameKind, Refusal, RuleResult};
use crate::path;

pub const MAX_NAME: usize = 128;
pub const MAX_FILES: usize = 3125;
pub const MAX_FILES_PER_FOLDER: usize = 250;
pub const MAX_SYMLINKS: u32 = 3;
pub const METADATA_SIZE: u64 = 14_000;
pub const BYTES_PER_MB: f64 = 1_000_000.0;

#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "C# converts the byte count to float before multiplying it by 1E-06f"
)]
pub fn calculate_file_size_mb(bytes: u64) -> f64 {
    f64::from(bytes as f32) * f64::from(1E-6_f32)
}

#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "Carpeta.GetSizeMB returns the unrounded expression as a C# float"
)]
pub fn calculate_stored_file_size_mb(bytes: u64) -> f32 {
    calculate_file_size_mb(bytes) as f32
}

/// File-content limit in UTF-16 code units.
pub const MAX_CONTENT: usize = 160_000;
/// `import_code` size limit in UTF-16 code units.
pub const MAX_IMPORTED_CODE: usize = 4_000_000;

pub fn check_folder_name(name: &str) -> RuleResult {
    check_name(name, NameKind::Folder)
}

pub fn check_file_name(name: &str) -> RuleResult {
    check_name(name, NameKind::File)
}

pub fn check_new_name(name: &str) -> RuleResult {
    check_name(name, NameKind::New)
}

pub fn check_target_name(name: &str) -> RuleResult {
    if !path::is_valid_name(name) {
        Err(Refusal::InvalidName(NameKind::New))
    } else if name.chars().count() > MAX_NAME {
        Err(Refusal::NameTooLong)
    } else {
        Ok(())
    }
}

fn check_name(name: &str, kind: NameKind) -> RuleResult {
    if !path::is_valid_name(name) {
        Err(Refusal::InvalidName(kind))
    } else if name.chars().count() > MAX_NAME {
        Err(Refusal::LongName)
    } else {
        Ok(())
    }
}

pub fn check_content(content: &str) -> RuleResult {
    if content.encode_utf16().count() > MAX_CONTENT {
        Err(Refusal::ContentTooLong)
    } else {
        Ok(())
    }
}
