use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataManager {
    root: PathBuf,
}

impl DataManager {
    pub const DAEMON_FOLDER_VARIABLE: &str = "GREYBEL_DAEMON_FOLDER";
    pub const TOOLCHAINS_VARIABLE: &str = "GREYBEL_TOOLCHAINS";
    pub const WORLDS_VARIABLE: &str = "GREYBEL_WORLDS";

    #[must_use]
    pub fn locate() -> Option<Self> {
        let find_home = || std::env::var_os("HOME").map(PathBuf::from);
        let data = if cfg!(target_os = "macos") {
            find_home().map(|home| home.join("Library/Application Support"))
        } else if cfg!(windows) {
            std::env::var_os("APPDATA")
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from)
        } else {
            std::env::var_os("XDG_DATA_HOME")
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from)
                .or_else(|| find_home().map(|home| home.join(".local/share")))
        };

        data.map(|data| Self::new(data.join("greybel")))
    }

    #[must_use]
    pub fn locate_or_temporary() -> Self {
        Self::locate().unwrap_or_else(|| Self::new(std::env::temp_dir().join("greybel")))
    }

    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    #[must_use]
    pub const fn root(&self) -> &PathBuf {
        &self.root
    }

    #[must_use]
    pub fn daemon_folder(&self) -> PathBuf {
        std::env::var_os(Self::DAEMON_FOLDER_VARIABLE)
            .filter(|folder| !folder.is_empty())
            .map_or_else(|| self.root.join("daemon"), PathBuf::from)
    }

    #[must_use]
    pub fn toolchains_folder(&self) -> PathBuf {
        std::env::var_os(Self::TOOLCHAINS_VARIABLE)
            .filter(|folder| !folder.is_empty())
            .map_or_else(|| self.root.join("toolchains"), PathBuf::from)
    }

    #[must_use]
    pub fn worlds_folder(&self) -> PathBuf {
        std::env::var_os(Self::WORLDS_VARIABLE)
            .filter(|folder| !folder.is_empty())
            .map_or_else(|| self.root.join("worlds"), PathBuf::from)
    }
}
