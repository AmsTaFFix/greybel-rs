use std::path::Path;

use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;

use crate::support::find::{create_project, create_uris};

#[test]
fn should_list_every_file_in_a_folder() {
    let folder = create_project();
    let found_uris = FsProvider::files(&folder.path().join("lib"));

    assert_eq!(found_uris, create_uris(&folder, &["lib/util.gs"]));
}

#[test]
fn should_list_a_file_on_its_own() {
    let folder = create_project();
    let found_uris = FsProvider::files(&folder.path().join("notes.txt"));

    assert_eq!(found_uris, create_uris(&folder, &["notes.txt"]));
}

#[test]
fn should_list_nothing_for_a_missing_path() {
    let folder = create_project();
    let found_uris = FsProvider::files(&folder.path().join("missing"));

    assert_eq!(found_uris, Vec::<Uri>::new());
}

#[test]
fn should_find_the_files_in_a_folder_matching_a_glob() {
    let folder = create_project();
    let found_uris = FsProvider::find_in(folder.path(), "*.{src,txt}");

    assert_eq!(found_uris, create_uris(&folder, &["main.src", "notes.txt"]));
}

#[test]
fn should_find_in_the_current_folder_for_an_empty_path() {
    let found_uris = FsProvider::find_in(Path::new(""), "Cargo.toml");

    assert_eq!(
        found_uris,
        vec![FsProvider::create_uri(Path::new("Cargo.toml"))]
    );
}

#[test]
fn should_show_a_file_in_the_current_folder_relative_to_it() {
    let uri = FsProvider::create_uri(Path::new("src/lib.rs"));

    assert_eq!(
        FsProvider::display_path(&uri),
        Path::new("src").join("lib.rs").display().to_string()
    );
}

#[test]
fn should_show_other_files_by_their_absolute_path() {
    let folder = create_project();
    let path = folder.path().join("main.src");

    let uri = FsProvider::create_uri(&path);

    assert_eq!(FsProvider::display_path(&uri), uri.fs_path());
}

#[test]
fn should_show_a_document_that_isnt_a_file_by_its_uri() {
    let uri = Uri::parse("untitled:Untitled-1").expect("a URI");

    assert_eq!(FsProvider::display_path(&uri), "untitled:Untitled-1");
}

#[test]
fn should_read_the_text_of_a_file_and_nothing_for_a_folder() {
    let folder = create_project();

    assert_eq!(
        FsProvider::text(&FsProvider::create_uri(&folder.path().join("notes.txt"))).as_deref(),
        Some(
            std::fs::read_to_string(folder.path().join("notes.txt"))
                .expect("notes")
                .as_str()
        )
    );
    assert_eq!(
        FsProvider::text(&FsProvider::create_uri(&folder.path().join("lib"))),
        None
    );
}
