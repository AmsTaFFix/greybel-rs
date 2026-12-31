use greyhack_world_core::{ConnectionFailure, FileFailure, LibraryId, ServiceFailure};

pub struct AptUpgradeReport {
    pub result: std::result::Result<bool, AptFailure>,
    pub malformed_repositories: usize,
}

impl AptUpgradeReport {
    pub(crate) fn new(result: std::result::Result<bool, AptFailure>) -> Self {
        Self {
            result,
            malformed_repositories: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub description: String,
    pub library: Option<LibraryId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Repository {
    pub address: String,
    pub packages: Vec<Package>,
}

impl Repository {
    #[must_use]
    pub fn package(&self, name: &str) -> Option<&Package> {
        self.packages.iter().find(|package| package.name == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageEntry {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AptFailure {
    NoCache,
    InvalidCache,
    InvalidAddress(String),
    ListedRepository(String),
    UnlistedRepository(String),
    UnknownRepository(String),
    NoMatch(String),
    UnknownPackage(String),
    MissingPackageFile(String),
    UnavailableComputer,
    MissingFolder(String),
    NoSpace,
    NoPermission,
    CopyFailure(FileFailure),
    NoInternet,
    EmptyPackageName,
    MissingSources,
    BinarySources,
    MalformedSources,
    MalformedCache,
    MissingLocalFile(String),
    Connection(ConnectionFailure),
    Service(ServiceFailure),
    MissingConfig,
    MalformedConfig,
    MalformedConfigUpgrade(String),
    MissingRepositoryFolder,
}
