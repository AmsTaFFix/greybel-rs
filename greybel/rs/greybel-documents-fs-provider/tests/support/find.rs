use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_test_support::TempFolder;

pub fn create_project() -> TempFolder {
    TempFolder::new(
        "greybel-documents-fs-provider",
        [
            ("main.src", ""),
            ("lib/util.gs", ""),
            ("notes.txt", ""),
            ("node_modules/dep/vendored.src", ""),
            (".config/hidden.src", ""),
        ],
    )
}

pub fn create_provider(folder: &TempFolder) -> FsProvider {
    FsProvider::new(
        PathResolution::new(["src"]).with_folders([FsProvider::create_uri(folder.path())]),
    )
}

pub fn create_uris(folder: &TempFolder, paths: &[&str]) -> Vec<Uri> {
    paths
        .iter()
        .map(|path| FsProvider::create_uri(&folder.path().join(path)))
        .collect()
}
