use greybel_documents::Uri;

use crate::support::path_mapping::create_mapping;

#[test]
fn should_map_a_file_below_the_root_into_the_ingame_directory() {
    let uri = Uri::memory("/project/lib/tool.src");
    let mapped_path = create_mapping().map(&uri);

    assert_eq!(mapped_path, "/root/lib/tool.src");
}

#[test]
fn should_not_map_a_sibling_folder_sharing_the_roots_name_as_prefix() {
    let uri = Uri::memory("/project2/tool.src");
    let mapped_path = create_mapping().map(&uri);

    assert_eq!(mapped_path, "/project2/tool.src");
}

#[test]
fn should_not_map_a_file_of_another_scheme() {
    let uri = Uri::file("/project/tool.src");
    let relative_path = create_mapping().relative_path(&uri);

    assert_eq!(relative_path, None);
}
