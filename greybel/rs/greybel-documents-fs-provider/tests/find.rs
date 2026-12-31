use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;

use crate::support::find::{create_project, create_provider, create_uris};

#[test]
fn should_find_the_files_matching_the_include_glob() {
    let folder = create_project();
    let found_uris = create_provider(&folder).find("**/*.{src,gs}", None);

    assert_eq!(
        found_uris,
        create_uris(
            &folder,
            &[
                ".config/hidden.src",
                "lib/util.gs",
                "main.src",
                "node_modules/dep/vendored.src"
            ]
        )
    );
}

#[test]
fn should_match_a_star_within_one_segment() {
    let folder = create_project();
    let found_uris = create_provider(&folder).find("*.src", None);

    assert_eq!(found_uris, create_uris(&folder, &["main.src"]));
}

#[test]
fn should_leave_out_the_folders_matching_the_exclude_glob() {
    let folder = create_project();
    let found_uris =
        create_provider(&folder).find("**/*.{src,gs}", Some("**/{node_modules,.*}/**"));

    assert_eq!(
        found_uris,
        create_uris(&folder, &["lib/util.gs", "main.src"])
    );
}

#[test]
fn should_find_nothing_for_an_invalid_include_glob() {
    let folder = create_project();
    let found_uris = create_provider(&folder).find("**/*.{src", None);

    assert_eq!(found_uris, Vec::<Uri>::new());
}

#[cfg(unix)]
#[test]
fn should_not_enter_a_symbolic_link_to_a_folder() {
    let folder = create_project();

    std::os::unix::fs::symlink(folder.path().join("lib"), folder.path().join("linked"))
        .expect("links the folder");

    let found_uris = create_provider(&folder).find("**/*.gs", None);

    assert_eq!(found_uris, create_uris(&folder, &["lib/util.gs"]));
}

#[test]
fn should_find_the_files_below_a_folder_by_their_path_from_the_workspace_folder() {
    let folder = create_project();
    let provider = create_provider(&folder);
    let below = |path: &str| {
        provider.find_below(
            &FsProvider::create_uri(&folder.path().join(path)),
            "lib/**/*.{src,gs}",
            Some("**/{node_modules,.*}/**"),
        )
    };

    assert_eq!(
        [below("lib"), below("lib/util.gs"), below("node_modules")],
        [
            create_uris(&folder, &["lib/util.gs"]),
            Vec::new(),
            Vec::new()
        ]
    );
}
