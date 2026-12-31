use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use greybel_source_map::{Location, SourceMap};

use crate::error::{BuildError, Result};
use crate::game_text::GameText;
use crate::options::SplitOptions;
use crate::output::{BuildOutput, OutputFile};

const IMPORT_CODE: &str = "import_code(";

#[derive(Debug)]
struct ImportCall {
    start: usize,
    end: usize,
    line_start: usize,
    target: Option<usize>,
    line: usize,
}

impl ImportCall {
    fn find_all(file: &OutputFile, files: &[OutputFile], output: &BuildOutput) -> Vec<Self> {
        let mut calls = Vec::new();

        for (start, _) in file.code.match_indices(IMPORT_CODE) {
            if file.code[..start].ends_with("//") {
                continue;
            }

            let after = start + IMPORT_CODE.len();
            let Some(end) = file.code[after..].find(')').map(|end| after + end + 1) else {
                continue;
            };
            let path = file.code[after..end - 1].replace('"', "");
            let target = files.iter().position(|candidate| {
                output.ingame_path(candidate)
                    == path.trim_matches(|character: char| character.is_whitespace())
            });

            calls.push(Self {
                start,
                end,
                line_start: file.code[..start].rfind('\n').map_or(0, |index| index + 1),
                target,
                line: file.code[..start].matches('\n').count(),
            });
        }

        calls
    }
}

pub(crate) struct OutputSplitter {
    max_chars: usize,
    upload_directory: String,
}

impl OutputSplitter {
    pub(crate) fn new(options: SplitOptions, upload_directory: &str) -> Self {
        Self {
            max_chars: options.max_chars,
            upload_directory: upload_directory.to_owned(),
        }
    }

    pub(crate) fn run(&self, output: &mut BuildOutput) -> Result<()> {
        let files = std::mem::take(&mut output.files);
        let entries: BTreeSet<usize> = files
            .iter()
            .enumerate()
            .filter(|(_, file)| output.entries.contains(&file.path))
            .map(|(index, _)| index)
            .collect();
        let imports: Vec<Vec<ImportCall>> = files
            .iter()
            .map(|file| ImportCall::find_all(file, &files, output))
            .collect();

        self.check_files(&files, &entries, &imports)?;

        let split_imports: BTreeSet<usize> = entries
            .iter()
            .flat_map(|&index| imports[index].iter())
            .filter_map(|import| import.target)
            .filter(|&target| GameText(&files[target].code).len() > self.max_chars)
            .collect();
        let mut split_files = BTreeMap::new();
        let mut path_table = files
            .iter()
            .map(|file| file.path.clone())
            .collect::<BTreeSet<_>>();

        for &index in &split_imports {
            if !entries.contains(&index) {
                split_files.insert(index, self.split_file(&files[index], &mut path_table)?);
            }
        }

        let mut result = Vec::new();
        let mut part_count = 0;

        for (index, file) in files.iter().enumerate() {
            if entries.contains(&index) {
                let (entry, parts) = if GameText(&file.code).len() > self.max_chars {
                    self.split_oversized_entry(
                        file,
                        &imports[index],
                        &split_files,
                        &mut path_table,
                    )?
                } else {
                    self.replace_entry_imports(file, &imports[index], &split_files)
                };

                part_count += parts.len();
                result.push(entry);
                result.extend(parts);
            } else if let Some(parts) = split_files.get(&index) {
                part_count += parts.len();
                result.extend(parts.iter().cloned());
            } else {
                result.push(file.clone());
            }
        }

        output.files = result;
        output.split_parts = part_count;

        Ok(())
    }

    fn check_files(
        &self,
        files: &[OutputFile],
        entries: &BTreeSet<usize>,
        imports: &[Vec<ImportCall>],
    ) -> Result<()> {
        for (index, file) in files.iter().enumerate() {
            if entries.contains(&index) {
                Self::check_import_length(file, &imports[index], files)?;
            } else {
                for import in &imports[index] {
                    if let Some(target) = import.target
                        && GameText(&files[target].code).len() > self.max_chars
                    {
                        return Err(BuildError::SplitImportDepth {
                            path: file.path.clone(),
                            dependency: files[target].path.clone(),
                        });
                    }
                }
            }
        }

        Ok(())
    }

    fn check_import_length(
        file: &OutputFile,
        imports: &[ImportCall],
        files: &[OutputFile],
    ) -> Result<()> {
        let mut length = GameText(&file.code).len();

        for import in imports {
            let Some(target) = import.target else {
                continue;
            };
            let call = &file.code[import.start..import.end];

            length = length
                .saturating_sub(GameText(call).len())
                .saturating_add(GameText(&files[target].code).len());
        }

        if length > BuildOutput::GAME_IMPORT_LIMIT {
            return Err(BuildError::SplitProgramLengthLimit {
                path: file.path.clone(),
                chars: length,
            });
        }

        Ok(())
    }

    fn split_oversized_entry(
        &self,
        file: &OutputFile,
        imports: &[ImportCall],
        split_files: &BTreeMap<usize, Vec<OutputFile>>,
        path_table: &mut BTreeSet<String>,
    ) -> Result<(OutputFile, Vec<OutputFile>)> {
        let lines: Vec<&str> = file.code.split('\n').collect();
        let import_lines: BTreeSet<usize> = imports.iter().map(|import| import.line).collect();
        let mut entry = EntryOutput::default();
        let mut parts = Vec::new();
        let mut position = 0;

        while position < lines.len() {
            if import_lines.contains(&position) {
                self.check_line(file, position, lines[position])?;

                let line =
                    self.replace_split_imports(lines[position], imports, position, split_files);

                entry.append(&line, file, position);
                position += 1;
                continue;
            }

            let start = position;
            let mut length = 0;

            while position < lines.len() && !import_lines.contains(&position) {
                self.check_line(file, position, lines[position])?;

                let line_length = GameText(lines[position]).len();
                let separator = usize::from(position > start);

                if position > start && length + separator + line_length > self.max_chars {
                    break;
                }

                length += separator + line_length;
                position += 1;
            }

            let part = Self::create_part(
                file,
                parts.len() + 1,
                lines[start..position].join("\n"),
                start..position,
                path_table,
            )?;

            entry.append_import(&self.format_import_line(&part));
            parts.push(part);
        }

        Ok((entry.finish(file), parts))
    }

    fn replace_entry_imports(
        &self,
        file: &OutputFile,
        imports: &[ImportCall],
        split_files: &BTreeMap<usize, Vec<OutputFile>>,
    ) -> (OutputFile, Vec<OutputFile>) {
        if !imports.iter().any(|import| {
            import
                .target
                .is_some_and(|target| split_files.contains_key(&target))
        }) {
            return (file.clone(), Vec::new());
        }

        let import_lines: BTreeSet<usize> = imports.iter().map(|import| import.line).collect();
        let mut entry = EntryOutput::default();

        for (position, line) in file.code.split('\n').enumerate() {
            let replacement = import_lines
                .contains(&position)
                .then(|| self.replace_split_imports(line, imports, position, split_files));

            match replacement {
                Some(replacement) if replacement != line => entry.append_import(&replacement),
                _ => entry.append(line, file, position),
            }
        }

        (entry.finish(file), Vec::new())
    }

    fn replace_split_imports(
        &self,
        line: &str,
        imports: &[ImportCall],
        position: usize,
        split_files: &BTreeMap<usize, Vec<OutputFile>>,
    ) -> String {
        let mut line = line.to_owned();

        for import in imports
            .iter()
            .filter(|import| import.line == position)
            .rev()
        {
            let Some(target) = import.target else {
                continue;
            };
            let Some(target_parts) = split_files.get(&target) else {
                continue;
            };
            let start = import.start - import.line_start;
            let end = import.end - import.line_start;
            let target_imports = target_parts
                .iter()
                .map(|part| self.format_import_line(part))
                .collect::<Vec<_>>()
                .join("\n");

            line.replace_range(start..end, &target_imports);
        }

        line
    }

    fn split_file(
        &self,
        file: &OutputFile,
        path_table: &mut BTreeSet<String>,
    ) -> Result<Vec<OutputFile>> {
        let lines: Vec<&str> = file.code.split('\n').collect();
        let mut parts = Vec::new();
        let mut start = 0;

        while start < lines.len() {
            let mut end = start;
            let mut length = 0;

            while end < lines.len() {
                self.check_line(file, end, lines[end])?;

                let separator = usize::from(end > start);
                let line_length = GameText(lines[end]).len();

                if end > start && length + separator + line_length > self.max_chars {
                    break;
                }

                length += separator + line_length;
                end += 1;
            }

            parts.push(Self::create_part(
                file,
                parts.len() + 1,
                lines[start..end].join("\n"),
                start..end,
                path_table,
            )?);
            start = end;
        }

        Ok(parts)
    }

    fn create_part(
        file: &OutputFile,
        index: usize,
        code: String,
        lines: Range<usize>,
        path_table: &mut BTreeSet<String>,
    ) -> Result<OutputFile> {
        let path = file.format_part_path(index);

        if !path_table.insert(path.clone()) {
            return Err(BuildError::SplitPartCollision {
                file: file.path.clone(),
                path,
            });
        }

        let first = u32::try_from(lines.start + 1).unwrap_or(u32::MAX);
        let last = u32::try_from(lines.end).unwrap_or(u32::MAX);

        Ok(OutputFile {
            source: file.source.clone(),
            path,
            code,
            source_map: file.source_map.slice(first, last),
        })
    }

    fn check_line(&self, file: &OutputFile, line: usize, code: &str) -> Result<()> {
        let chars = GameText(code).len();

        if chars > self.max_chars {
            return Err(BuildError::SplitLineLengthLimit {
                path: file.path.clone(),
                line: line + 1,
                chars,
                max_chars: self.max_chars,
            });
        }

        Ok(())
    }

    fn format_import_line(&self, part: &OutputFile) -> String {
        format!(
            "import_code(\"{}/{}\")",
            self.upload_directory.trim_end_matches('/'),
            part.path
        )
    }
}

#[derive(Default)]
struct EntryOutput {
    lines: Vec<String>,
    map_lines: Vec<Option<(String, u32)>>,
}

impl EntryOutput {
    fn append(&mut self, code: &str, file: &OutputFile, original_line: usize) {
        let location = file
            .source_map
            .locate(
                u32::try_from(original_line)
                    .unwrap_or(u32::MAX)
                    .saturating_add(1),
            )
            .map(|location| (location.source.to_owned(), location.line));

        for line in code.split('\n') {
            self.lines.push(line.to_owned());
            self.map_lines.push(location.clone());
        }
    }

    fn append_import(&mut self, code: &str) {
        for line in code.split('\n') {
            self.lines.push(line.to_owned());
            self.map_lines.push(None);
        }
    }

    fn finish(self, file: &OutputFile) -> OutputFile {
        OutputFile {
            source: file.source.clone(),
            path: file.path.clone(),
            code: self.lines.join("\n"),
            source_map: SourceMap::from_lines(self.map_lines.iter().map(|location| {
                location
                    .as_ref()
                    .map(|(source, line)| Location::new(source, *line))
            })),
        }
    }
}

impl OutputFile {
    fn format_part_path(&self, index: usize) -> String {
        let (stem, extension) = self.path.rsplit_once('.').unwrap_or((&self.path, "src"));

        format!("{stem}.{index}.{extension}")
    }
}
