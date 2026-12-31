use std::sync::LazyLock;

use super::contraction::{Contraction, parse_contractions};
use super::indexer::{CATEGORY, IGNORABLE_FLAGS, LEVEL1, LEVEL2, LEVEL3};

const CORE: &[u8] = include_bytes!("core.bin");
const TAILORING: &[u8] = include_bytes!("tailoring.bin");
const UNASSIGNED_BITMAP: &[u8; 0x10000 / 8] = include_bytes!("unassigned.bin");

const RESOURCE_VERSION: u8 = 3;
const INVARIANT_LCID: u32 = 127;
const UNSAFE_FLAG_LENGTH: usize = 96;

pub(super) struct CollationData {
    ignorable_flags: &'static [u8],
    categories: &'static [u8],
    level1: &'static [u8],
    level2: &'static [u8],
    level3: &'static [u8],
    pub(super) contractions: Vec<Contraction>,
    pub(super) french_sort: bool,
    unsafe_flags: [u8; UNSAFE_FLAG_LENGTH],
}

pub(super) static TABLES: LazyLock<CollationData> = LazyLock::new(CollationData::load);

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("four bytes"))
}

fn read_usize(bytes: &[u8], offset: usize) -> usize {
    usize::try_from(read_u32(bytes, offset)).expect("a table offset")
}

impl CollationData {
    fn load() -> Self {
        assert_eq!(CORE[0], RESOURCE_VERSION, "collation.core.bin version");
        assert_eq!(
            TAILORING[0], RESOURCE_VERSION,
            "collation.tailoring.bin version"
        );

        let mut offset = 1;
        let mut read_section = || {
            let length = read_usize(CORE, offset);

            offset += 4;

            let bytes = &CORE[offset..offset + length];

            offset += length;

            bytes
        };
        let ignorable_flags = read_section();
        let categories = read_section();
        let level1 = read_section();
        let level2 = read_section();
        let level3 = read_section();

        let mut offset = 1;
        let count = read_usize(TAILORING, offset);

        offset += 4;

        let mut invariant_entry = None;

        for _ in 0..count {
            let lcid = read_u32(TAILORING, offset);
            let index = read_usize(TAILORING, offset + 4);
            let length = read_usize(TAILORING, offset + 8);
            let french_sort = TAILORING[offset + 12] != 0;

            offset += 13;
            if lcid == INVARIANT_LCID {
                invariant_entry = Some((index, length, french_sort));
            }
        }

        offset += 2;

        let unit_count = read_usize(TAILORING, offset);

        offset += 4;

        let tailoring: Vec<u16> = TAILORING[offset..offset + unit_count * 2]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        let (index, length, french_sort) =
            invariant_entry.expect("the invariant culture's tailoring");
        let contractions = parse_contractions(&tailoring[index..], length);

        let mut unsafe_flags = [0; UNSAFE_FLAG_LENGTH];

        for contraction in contractions
            .iter()
            .filter(|contraction| contraction.source.len() > 1)
        {
            for &unit in &contraction.source {
                unsafe_flags[usize::from(unit / 8)] |= 1 << (unit & 7);
            }
        }

        Self {
            ignorable_flags,
            categories,
            level1,
            level2,
            level3,
            contractions,
            french_sort,
            unsafe_flags,
        }
    }

    pub(super) fn category(&self, code_point: i32) -> u8 {
        self.categories[to_table_index(CATEGORY.index(code_point))]
    }

    pub(super) fn level1(&self, code_point: i32) -> u8 {
        self.level1[to_table_index(LEVEL1.index(code_point))]
    }

    pub(super) fn level2(&self, code_point: i32) -> u8 {
        self.level2[to_table_index(LEVEL2.index(code_point))]
    }

    pub(super) fn level3(&self, code_point: i32) -> u8 {
        self.level3[to_table_index(LEVEL3.index(code_point))]
    }

    fn is_ignorable_with(&self, code_point: i32, flag: u8) -> bool {
        if code_point == 0 {
            return true;
        }

        if flag & 1 != 0 {
            if is_unassigned(code_point) {
                return true;
            }

            if (55424..56192).contains(&code_point) {
                return true;
            }
        }

        let index = IGNORABLE_FLAGS.index(code_point);

        index >= 0 && self.ignorable_flags[to_table_index(index)] & flag != 0
    }

    pub(super) fn is_ignorable(&self, code_point: i32) -> bool {
        self.is_ignorable_with(code_point, 1)
    }

    pub(super) fn is_ignorable_non_spacing(&self, code_point: i32) -> bool {
        self.is_ignorable_with(code_point, 4)
    }

    pub(super) fn is_safe(&self, code_point: i32) -> bool {
        let Ok(code_point) = usize::try_from(code_point) else {
            return true;
        };

        code_point / 8 >= UNSAFE_FLAG_LENGTH
            || self.unsafe_flags[code_point / 8] & (1 << (code_point % 8)) == 0
    }
}

fn to_table_index(index: i32) -> usize {
    usize::try_from(index).expect("an index the table covers")
}

fn is_unassigned(code_point: i32) -> bool {
    let unit = usize::from(code_point as u16);

    UNASSIGNED_BITMAP[unit / 8] & (1 << (unit % 8)) != 0
}
