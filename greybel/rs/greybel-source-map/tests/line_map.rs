use greybel_source_map::{LineMap, Mapping, SourceMap};

use crate::support::create_location;

#[test]
fn should_store_a_map_as_its_sources_and_mapping_arrays() {
    let map = SourceMap::from_lines([
        Some(create_location("main.src", 1)),
        Some(create_location("main.src", 2)),
        Some(create_location("lib.src", 7)),
    ]);
    let json = LineMap::from_source_map(&map).to_json();

    assert_eq!(
        json,
        r#"{"sources":["main.src","lib.src"],"mappings":[[1,2,0,1],[3,3,1,7]]}"#
    );
    assert_eq!(LineMap::read(&json).unwrap().to_source_map(), map);
}

#[test]
fn should_drop_stored_mappings_naming_no_source_or_overlapping_an_earlier_one() {
    let json = r#"{"sources":["main.src"],"mappings":[[3,4,0,1],[1,1,2,1],[4,5,0,9],[6,7]]}"#;
    let map = LineMap::read(json).unwrap().to_source_map();

    assert_eq!(map.mappings(), [Mapping::new(3, 4, 0, 1)]);
    assert_eq!(map.locate(4), Some(create_location("main.src", 2)));
}
