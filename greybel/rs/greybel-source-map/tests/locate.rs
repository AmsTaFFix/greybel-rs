use greybel_source_map::SourceMap;

use crate::support::create_location;

#[test]
fn should_locate_a_line_in_its_source() {
    let map = SourceMap::from_lines([
        Some(create_location("main.src", 1)),
        None,
        Some(create_location("lib.src", 7)),
        Some(create_location("lib.src", 8)),
    ]);

    assert_eq!(map.locate(1), Some(create_location("main.src", 1)));
    assert_eq!(map.locate(2), None);
    assert_eq!(map.locate(4), Some(create_location("lib.src", 8)));
    assert_eq!(map.locate(5), None);
}
