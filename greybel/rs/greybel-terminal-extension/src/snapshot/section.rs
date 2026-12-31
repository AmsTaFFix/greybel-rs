use crate::SnapshotSection;

/// The sections snapshots carry, as `SetSnapshotSections` sets them; every section is on from `Hello`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapshotSectionSet {
    mask: u32,
}

impl SnapshotSectionSet {
    pub const ALL: Self = Self::new(&[
        SnapshotSection::Terminal,
        SnapshotSection::Input,
        SnapshotSection::Stats,
    ]);
    pub const EMPTY: Self = Self { mask: 0 };

    #[must_use]
    pub const fn new(sections: &[SnapshotSection]) -> Self {
        let mut mask = 0;
        let mut index = 0;

        while index < sections.len() {
            mask |= Self::bit(sections[index]);
            index += 1;
        }

        Self { mask }
    }

    #[must_use]
    pub const fn contains(self, section: SnapshotSection) -> bool {
        self.mask & Self::bit(section) != 0
    }

    const fn bit(section: SnapshotSection) -> u32 {
        match section {
            SnapshotSection::Terminal => 1,
            SnapshotSection::Input => 2,
            SnapshotSection::Stats => 4,
        }
    }
}

impl Default for SnapshotSectionSet {
    fn default() -> Self {
        Self::ALL
    }
}
