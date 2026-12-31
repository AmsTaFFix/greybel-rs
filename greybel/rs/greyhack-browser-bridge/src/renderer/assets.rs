use std::path::{Component, Path, PathBuf};

/// The files Ultralight may read: its own resources and the `.imgsrc` files that name registered images. Pages get
/// nothing else, so a page cannot load another page without the request policy.
pub struct AssetFolder {
    folder: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Asset {
    /// The `IMGSRC-V1` text naming a registered image.
    ImageSource(String),
    Resource(PathBuf),
}

impl AssetFolder {
    const IMAGE_SOURCE_EXTENSION: &str = "imgsrc";
    /// Folder of Ultralight's resources (`icudt67l.dat`, `cacert.pem`) below the plugin folder, also the resource
    /// prefix Ultralight requests them with.
    pub const RESOURCES: &str = "resources";

    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub fn resolve(&self, path: &str) -> Option<Asset> {
        let path = Path::new(path.trim_start_matches(['/', '\\']));

        if path
            .extension()
            .is_some_and(|extension| extension == Self::IMAGE_SOURCE_EXTENSION)
        {
            return path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .filter(|id| !id.is_empty())
                .map(|id| Asset::ImageSource(id.to_owned()));
        }

        let mut components = path.components();

        if components.next() != Some(Component::Normal(Self::RESOURCES.as_ref())) {
            return None;
        }

        if !components
            .clone()
            .all(|component| matches!(component, Component::Normal(_)))
        {
            return None;
        }

        let file = self.folder.join(Self::RESOURCES).join(components.as_path());

        file.is_file().then_some(Asset::Resource(file))
    }

    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        match self.resolve(path)? {
            Asset::ImageSource(id) => Some(format!("IMGSRC-V1\n{id}").into_bytes()),
            Asset::Resource(file) => std::fs::read(file).ok(),
        }
    }

    pub fn mime_type(path: &str) -> &'static str {
        let extension = Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase);

        match extension.as_deref() {
            Some(Self::IMAGE_SOURCE_EXTENSION) => "text/plain",
            Some("pem") => "application/x-pem-file",
            _ => "application/octet-stream",
        }
    }
}
