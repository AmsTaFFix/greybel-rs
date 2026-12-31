pub(super) struct Indexer {
    ranges: &'static [(i32, i32)],
    default_index: i32,
}

impl Indexer {
    pub(super) fn index(&self, code_point: i32) -> i32 {
        let mut start_index = 0;

        for &(start, end) in self.ranges {
            if code_point < start {
                return self.default_index;
            }

            if code_point < end {
                return code_point - start + start_index;
            }

            start_index += end - start;
        }

        self.default_index
    }
}

pub(super) const IGNORABLE_FLAGS: Indexer = Indexer {
    ranges: &[(0, 13312), (40960, 42240), (63744, 65536)],
    default_index: -1,
};
pub(super) const CATEGORY: Indexer = Indexer {
    ranges: &[
        (0, 4608),
        (7680, 10240),
        (12288, 13312),
        (19968, 40960),
        (44032, 55216),
        (63744, 65536),
    ],
    default_index: 0,
};
pub(super) const LEVEL1: Indexer = CATEGORY;
pub(super) const LEVEL2: Indexer = Indexer {
    ranges: &[(0, 3840), (7680, 10240), (12288, 13312), (64256, 65536)],
    default_index: 0,
};
pub(super) const LEVEL3: Indexer = Indexer {
    ranges: &[(0, 4608), (7680, 10240), (12288, 13312), (64256, 65536)],
    default_index: 0,
};
