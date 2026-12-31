use std::collections::BTreeMap;

use greybel_builder::SourceMapIndex;
use greybel_source_map::{LineMap, Location, SourceMap};

#[test]
fn should_match_a_relative_path_with_windows_separators() {
    let index = SourceMapIndex {
        ingame_directory: "/root/build".to_owned(),
        build_directory: None,
        files: BTreeMap::from([("build/main.src".to_owned(), LineMap::default())]),
    };

    assert_eq!(index.file_path("build\\main.src"), Some("build/main.src"));
}

#[test]
fn should_write_each_mapping_as_first_last_source_and_line() {
    let map = SourceMap::from_lines([
        Some(Location::new("file:///p/a.src", 3)),
        Some(Location::new("file:///p/a.src", 4)),
        None,
    ]);
    let index = SourceMapIndex {
        ingame_directory: "/root/build".to_owned(),
        build_directory: None,
        files: BTreeMap::from([("a.src".to_owned(), LineMap::from_source_map(&map))]),
    };

    assert_eq!(
        index.output_file().code,
        r#"{"ingameDirectory":"/root/build","files":{"a.src":{"sources":["file:///p/a.src"],"mappings":[[1,2,0,3]]}}}"#
    );
    assert_eq!(
        index
            .find_source_map("/root/build/a.src")
            .and_then(|map| map.locate(2).map(|location| location.line)),
        Some(4)
    );
}
