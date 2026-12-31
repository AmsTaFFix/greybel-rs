use std::path::{Path, PathBuf};

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_project::{OpenOptions, Project};
use path_slash::PathExt as _;
use schemars::JsonSchema;
use serde::Deserialize;

use super::{OptionalText, RequestError, SourceDocument};

/// The program of a request: GreyScript `code`, a file at `path`, or an entry of a `project`; `code` and `project`
/// also combine into a snippet in the project. Without any of them, use the project of the `greybel.json` in the
/// current folder.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct ProgramSelection {
    /// GreyScript source; imports resolve from the current folder, or with `project` from a virtual `code.src` in the
    /// entry's folder.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub code: Option<String>,
    /// Path of a GreyScript file; the `greybel.json` in its folder or above applies.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub path: Option<String>,
    /// A project: the folder of its `greybel.json`, or that file. The program is one of its `entries`, chosen with
    /// `entry`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub project: Option<String>,
    /// With `project`, the entry as `greybel.json` lists it, such as `src/main.src`, or its file name; optional for one
    /// entry.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub entry: Option<String>,
}

struct EntryTable {
    location: String,
    entries: Vec<(String, Uri)>,
}

impl ProgramSelection {
    pub const fn is_empty(&self) -> bool {
        self.code.is_none() && self.path.is_none() && self.project.is_none() && self.entry.is_none()
    }

    pub const fn is_implicit(&self) -> bool {
        self.code.is_none() && self.path.is_none() && self.project.is_none()
    }

    pub fn describe_implicit_entry(source: &SourceDocument) -> Option<String> {
        let SourceDocument::File(uri) = source else {
            return None;
        };
        let path = uri.fs_path();
        let relative = std::env::current_dir()
            .ok()
            .and_then(|folder| {
                Path::new(&path)
                    .strip_prefix(folder)
                    .ok()
                    .map(Path::to_owned)
            })
            .map_or(path.clone(), |relative| {
                relative.to_slash_lossy().into_owned()
            });

        Some(format!(
            "No `code`, `path` or `project` was given, so the program is `{relative}`, an entry of the `{}` in the \
             current folder.",
            Project::FILE_NAME
        ))
    }

    fn select_current_project(mut self) -> Self {
        if self.is_implicit() {
            self.project = std::env::current_dir()
                .ok()
                .filter(|folder| folder.join(Project::FILE_NAME).is_file())
                .map(|folder| folder.display().to_string());
        }

        self
    }

    pub fn into_source(self) -> Result<SourceDocument, RequestError> {
        let selection = self.select_current_project();
        let names: Vec<&str> = [
            ("`code`", selection.code.is_some()),
            ("`path`", selection.path.is_some()),
            ("`project`", selection.project.is_some()),
        ]
        .into_iter()
        .filter_map(|(name, is_present)| is_present.then_some(name))
        .collect();
        let has_path = selection.path.is_some();
        let ProgramSelection {
            code,
            path,
            project,
            entry,
        } = selection;

        if has_path && names.len() > 1 {
            return Err(RequestError::SeveralSources {
                names: names.join(" and "),
            });
        }

        if entry.is_some() && project.is_none() {
            return Err(RequestError::EntryWithoutProject);
        }

        match (code, path, project) {
            (Some(code), None, None) => Ok(SourceDocument::Code(code)),
            (Some(code), None, Some(project)) => {
                let entries = EntryTable::read(&project)?;
                let folder = match entry {
                    Some(entry) => entries.select(Some(&entry))?,
                    None => entries.first()?,
                }
                .dirname()
                .unwrap_or_else(|_| FsProvider::create_uri(Path::new(".")));

                Ok(SourceDocument::ProjectCode { code, folder })
            }
            (None, Some(path), None) => SourceDocument::from_path(&path),
            (None, None, Some(project)) => EntryTable::read(&project)?
                .select(entry.as_deref())
                .map(SourceDocument::File),
            _ => Err(RequestError::NoSource),
        }
    }

    pub fn into_files(self) -> Result<Vec<Uri>, RequestError> {
        let selection = self.select_current_project();

        if selection.code.is_some() {
            return Err(RequestError::FileRequirement);
        }

        match (&selection.project, &selection.entry) {
            (Some(project), None) if selection.path.is_none() => {
                EntryTable::read(project)?.into_files()
            }
            _ => match selection.into_source()? {
                SourceDocument::File(uri) => Ok(vec![uri]),
                SourceDocument::Code(_) | SourceDocument::ProjectCode { .. } => {
                    Err(RequestError::FileRequirement)
                }
            },
        }
    }
}

impl EntryTable {
    pub fn read(project: &str) -> Result<Self, RequestError> {
        let path = Path::new(project);
        let manifest: PathBuf = if path.is_dir() {
            path.join(Project::FILE_NAME)
        } else {
            path.to_owned()
        };

        if !manifest.is_file() {
            return Err(RequestError::MissingManifest { path: manifest });
        }

        let uri = FsProvider::create_uri(&manifest);
        let folder = uri.dirname().unwrap_or_else(|_| uri.clone());
        let options = OpenOptions {
            folder: &folder,
            profile: None,
            read: FsProvider::text,
        };
        let project = Project::open(&uri, options)?;
        let entries = project
            .manifest
            .entries
            .iter()
            .filter_map(|entry| Some((entry.clone(), project.resolve(entry)?)))
            .collect();

        Ok(Self {
            location: manifest.display().to_string(),
            entries,
        })
    }

    pub fn select(self, entry: Option<&str>) -> Result<Uri, RequestError> {
        let names: Vec<String> = self.entries.iter().map(|(name, _)| name.clone()).collect();

        match entry {
            None => match self.entries.as_slice() {
                [] => Err(RequestError::NoEntries {
                    location: self.location,
                }),
                [(_, uri)] => Ok(uri.clone()),
                _ => Err(RequestError::EntryChoice {
                    location: self.location,
                    entries: names,
                }),
            },
            Some(entry) => {
                let name = Self::normalize_name(entry);

                self.entries
                    .into_iter()
                    .find(|(entry_name, uri)| {
                        Self::normalize_name(entry_name) == name
                            || Path::new(&uri.fs_path()).ends_with(&name)
                    })
                    .map(|(_, uri)| uri)
                    .ok_or_else(|| RequestError::UnknownEntry {
                        location: self.location,
                        entry: entry.to_owned(),
                        entries: names,
                    })
            }
        }
    }

    fn normalize_name(name: &str) -> String {
        name.trim_start_matches("./")
            .trim_start_matches(".\\")
            .replace('\\', "/")
    }

    pub fn first(self) -> Result<Uri, RequestError> {
        self.entries
            .into_iter()
            .next()
            .map(|(_, uri)| uri)
            .ok_or(RequestError::NoEntries {
                location: self.location,
            })
    }

    pub fn into_files(self) -> Result<Vec<Uri>, RequestError> {
        if self.entries.is_empty() {
            return Err(RequestError::NoEntries {
                location: self.location,
            });
        }

        Ok(self.entries.into_iter().map(|(_, uri)| uri).collect())
    }
}
