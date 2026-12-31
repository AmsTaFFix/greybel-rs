use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::error::{PathContext, ReferenceError};

pub(super) fn write_json(value: &Value, path: &Path) -> Result<(), ReferenceError> {
    let mut text = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut text, formatter);

    serde::Serialize::serialize(value, &mut serializer)?;
    text.push(b'\n');

    fs::write(path, text).with_path(path)
}

pub(super) fn run_tool(command: &mut Command) -> Result<(), ReferenceError> {
    let output = command.output().map_err(|source| ReferenceError::Io {
        path: PathBuf::from(command.get_program()),
        source,
    })?;

    if output.status.success() {
        return Ok(());
    }

    Err(ReferenceError::Command {
        command: format!("{command:?}"),
        detail: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

pub(super) fn replace_folder(folder: &Path) -> Result<(), ReferenceError> {
    if folder.exists() {
        fs::remove_dir_all(folder).with_path(folder)?;
    }

    fs::create_dir_all(folder).with_path(folder)
}

pub(super) fn copy_folder(
    from: &Path,
    to: &Path,
    accepts: &dyn Fn(&str) -> bool,
) -> Result<(), ReferenceError> {
    fs::create_dir_all(to).with_path(to)?;
    for entry in fs::read_dir(from).with_path(from)? {
        let entry = entry.with_path(from)?;
        let name = entry.file_name();

        if !accepts(&name.to_string_lossy()) {
            continue;
        }

        let source = entry.path();
        let target = to.join(&name);

        if entry.file_type().with_path(&source)?.is_dir() {
            copy_folder(&source, &target, &|_| true)?;
        } else {
            fs::copy(&source, &target).with_path(&source)?;
        }
    }

    Ok(())
}
