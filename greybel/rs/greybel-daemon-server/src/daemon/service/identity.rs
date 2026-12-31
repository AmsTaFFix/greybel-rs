use std::cmp::Ordering;
use std::path::{Component, Path, PathBuf};

use crate::protocol::server::{ServiceKey, ServiceParameter, StartFailure};

/// Compares service keys by name and normalized parameters, but exposes the first requester's original key.
/// Resolved folders are internal so Windows `\\?\` paths do not reach clients.
#[derive(Clone, Debug)]
pub(in crate::daemon) struct ServiceIdentity {
    key: ServiceKey,
    parameters: Vec<IdentityParameter>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum IdentityParameter {
    Text(String),
    Folder(PathBuf),
    Port(u16),
}

impl ServiceIdentity {
    pub(in crate::daemon) fn from_key(key: &ServiceKey) -> Result<Self, StartFailure> {
        let parameters = key
            .parameters
            .iter()
            .map(|parameter| match parameter {
                ServiceParameter::Text { value } => Ok(IdentityParameter::Text(value.clone())),
                ServiceParameter::Folder { path } if Path::new(path).is_absolute() => Ok(
                    IdentityParameter::Folder(Self::normalize_folder(Path::new(path))),
                ),
                ServiceParameter::Folder { path } => {
                    Err(StartFailure::RelativeFolder { path: path.clone() })
                }
                ServiceParameter::Port { port } => Ok(IdentityParameter::Port(*port)),
            })
            .collect::<Result<_, _>>()?;

        Ok(Self {
            key: key.clone(),
            parameters,
        })
    }

    pub(in crate::daemon) const fn key(&self) -> &ServiceKey {
        &self.key
    }

    /// Resolves `.` and `..`, then the symbolic links and letter case of the part of the path that exists, as a folder
    /// may not exist before its service creates it.
    fn normalize_folder(path: &Path) -> PathBuf {
        let mut folder = PathBuf::new();

        for component in path.components() {
            match component {
                Component::CurDir => {}
                Component::ParentDir => {
                    folder.pop();
                }
                component => folder.push(component),
            }
        }

        let mut ancestor = folder.as_path();
        let mut absent_names = Vec::new();

        loop {
            if let Ok(canonical) = std::fs::canonicalize(ancestor) {
                return absent_names
                    .into_iter()
                    .rev()
                    .fold(canonical, |path, name| path.join(name));
            }

            match (ancestor.parent(), ancestor.file_name()) {
                (Some(parent), Some(name)) => {
                    absent_names.push(name.to_owned());
                    ancestor = parent;
                }
                _ => return folder,
            }
        }
    }
}

impl PartialEq for ServiceIdentity {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for ServiceIdentity {}

impl PartialOrd for ServiceIdentity {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ServiceIdentity {
    fn cmp(&self, other: &Self) -> Ordering {
        (&self.key.name, &self.parameters).cmp(&(&other.key.name, &other.parameters))
    }
}
