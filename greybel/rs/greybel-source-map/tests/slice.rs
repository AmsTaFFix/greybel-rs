use greybel_source_map::{Mapping, SourceMap};

use crate::support::create_location;

#[test]
fn should_slice_and_rebase_output_lines() {
    let map = SourceMap::from_lines([
        Some(create_location("main.src", 1)),
        Some(create_location("main.src", 2)),
        None,
        Some(create_location("lib.src", 4)),
        Some(create_location("lib.src", 5)),
        Some(create_location("main.src", 3)),
    ]);

    let slice = map.slice(2, 5);

    assert_eq!(slice.sources(), map.sources());
    assert_eq!(
        slice.mappings(),
        [Mapping::new(1, 1, 0, 2), Mapping::new(3, 4, 1, 4),]
    );
    assert_eq!(slice.locate(1), map.locate(2));
    assert_eq!(slice.locate(3), map.locate(4));
    assert_eq!(slice.locate(4), map.locate(5));
    assert!(slice.locate(5).is_none());
}
