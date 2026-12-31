use std::fs::{File, OpenOptions};
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};

use greybel_core::{ColumnSettings, LineIndex};
use greybel_documents_fs_provider::FsProvider;
use greybel_type_analyzer::{TextEdit, WorkspaceEdit};

use super::{CodeError, CodeProject};

pub struct EditWriter<'p> {
    project: &'p CodeProject,
}

impl<'p> EditWriter<'p> {
    pub const fn new(project: &'p CodeProject) -> Self {
        Self { project }
    }

    pub fn plan(&self, edit: &WorkspaceEdit) -> Result<EditPlan, CodeError> {
        let mut files = Vec::new();

        for (uri, edits) in &edit.changes {
            let display_path = FsProvider::display_path(uri);
            let source = self
                .project
                .read_text(uri)
                .filter(|_| self.project.is_project_file(uri));
            let (Some(path), Some(source)) = (FsProvider::path(uri), source) else {
                return Err(CodeError::NotEditable(display_path));
            };
            let Some(text) = Self::apply(&source, edits) else {
                return Err(CodeError::InvalidEdit(display_path));
            };
            let mut original = Vec::new();
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .and_then(|mut file| file.read_to_end(&mut original).map(|_| file))
                .map_err(|error| CodeError::Write {
                    path: display_path.clone(),
                    error,
                })?;

            files.push(FileChange {
                display_path,
                file,
                original,
                text,
            });
        }

        Ok(EditPlan { files })
    }

    fn apply(source: &str, edits: &[TextEdit]) -> Option<String> {
        let lines = LineIndex::new(source);
        let mut ranges = edits
            .iter()
            .map(|edit| {
                let start = lines.offset(edit.range.start, ColumnSettings::default())? as usize;
                let end = lines.offset(edit.range.end, ColumnSettings::default())? as usize;
                let is_valid =
                    start <= end && source.is_char_boundary(start) && source.is_char_boundary(end);

                is_valid.then_some((start, end, edit.new_text.as_str()))
            })
            .collect::<Option<Vec<_>>>()?;

        ranges.sort_unstable();
        ranges.dedup();

        if ranges.windows(2).any(|pair| pair[0].1 > pair[1].0) {
            return None;
        }

        let mut text = source.to_owned();

        for &(start, end, new_text) in ranges.iter().rev() {
            text.replace_range(start..end, new_text);
        }

        Some(text)
    }
}

pub struct EditPlan {
    files: Vec<FileChange>,
}

struct FileChange {
    display_path: String,
    file: File,
    original: Vec<u8>,
    text: String,
}

impl EditPlan {
    /// Restores files already written if any write fails.
    pub fn write(mut self) -> Result<(), CodeError> {
        for index in 0..self.files.len() {
            let entry = &mut self.files[index];
            let Err(error) = Self::replace(&mut entry.file, entry.text.as_bytes()) else {
                continue;
            };
            let path = entry.display_path.clone();
            let restore_failures: Vec<String> = self.files[..=index]
                .iter_mut()
                .filter_map(|entry| {
                    Self::replace(&mut entry.file, &entry.original)
                        .err()
                        .map(|_| entry.display_path.clone())
                })
                .collect();

            return Err(if restore_failures.is_empty() {
                CodeError::Write { path, error }
            } else {
                CodeError::Restore {
                    path,
                    error,
                    files: restore_failures.join(", "),
                }
            });
        }

        Ok(())
    }

    fn replace(file: &mut File, bytes: &[u8]) -> std::io::Result<()> {
        file.seek(SeekFrom::Start(0))?;
        file.set_len(0)?;
        file.write_all(bytes)?;

        file.flush()
    }
}
