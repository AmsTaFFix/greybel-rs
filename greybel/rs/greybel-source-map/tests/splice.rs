use greybel_source_map::SourceMap;

use crate::support::create_location;

/// Matches the line mapping produced by Grey Hack's `HelperImport.GetInfoErrorUpdated` for imported binaries.
#[test]
fn should_put_the_lines_of_an_import_in_place_of_its_line() {
    let mut map = SourceMap::from_source("", 4);

    map.splice(2, &SourceMap::from_source("lib.src", 3), 3);

    let lines: Vec<_> = (1..=7).map(|line| map.locate(line)).collect();

    assert_eq!(
        lines,
        [
            Some(create_location("", 1)),
            Some(create_location("lib.src", 1)),
            Some(create_location("lib.src", 2)),
            Some(create_location("lib.src", 3)),
            Some(create_location("", 3)),
            Some(create_location("", 4)),
            None,
        ]
    );
}

#[test]
fn should_keep_the_mappings_of_an_import_inside_a_mapped_line() {
    let mut map = SourceMap::from_lines([
        Some(create_location("main.src", 1)),
        Some(create_location("main.src", 2)),
    ]);
    let import = SourceMap::from_lines([None, Some(create_location("inner.src", 5))]);

    map.splice(1, &import, 2);

    assert_eq!(map.locate(1), None);
    assert_eq!(map.locate(2), Some(create_location("inner.src", 5)));
    assert_eq!(map.locate(3), Some(create_location("main.src", 2)));
}

#[test]
fn should_leave_out_the_mappings_of_an_import_past_its_lines() {
    let mut map = SourceMap::from_source("", 1);

    map.splice(1, &SourceMap::from_source("lib.src", 5), 2);

    assert_eq!(map.locate(2), Some(create_location("lib.src", 2)));
    assert_eq!(map.locate(3), None);
}
