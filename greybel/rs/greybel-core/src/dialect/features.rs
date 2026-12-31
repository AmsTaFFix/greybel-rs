use std::ops::BitOr;

/// Greybel-only syntax, written as plain GreyScript in builds; strict mode has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SyntaxFeatures(u32);

impl SyntaxFeatures {
    pub const ALL: Self = Self((1 << 17) - 1);
    pub const ASSERT: Self = Self(1 << 6);
    pub const CLASSES: Self = Self(1 << 15);
    pub const COALESCE: Self = Self(1 << 13);
    pub const DECLARATIONS: Self = Self(1 << 2);
    pub const DESTRUCTURING_ASSIGNMENTS: Self = Self(1 << 8);
    pub const ENUM: Self = Self(1 << 3);
    pub const EXPORT: Self = Self(1 << 11);
    pub const FOR_INDEX: Self = Self(1 << 9);
    pub const MAP_SHORTHAND: Self = Self(1 << 5);
    /// Feature names in `greybel.json`'s `syntax` object.
    pub const NAMES: [(&'static str, Self); 17] = [
        ("number-literals", Self::NUMBER_LITERALS),
        ("templates", Self::TEMPLATES),
        ("declarations", Self::DECLARATIONS),
        ("enum", Self::ENUM),
        ("spread", Self::SPREAD),
        ("map-shorthand", Self::MAP_SHORTHAND),
        ("assert", Self::ASSERT),
        ("short-functions", Self::SHORT_FUNCTIONS),
        ("destructuring-assignments", Self::DESTRUCTURING_ASSIGNMENTS),
        ("for-index", Self::FOR_INDEX),
        ("switch", Self::SWITCH),
        ("export", Self::EXPORT),
        ("ternary", Self::TERNARY),
        ("coalesce", Self::COALESCE),
        ("optional-chains", Self::OPTIONAL_CHAINS),
        ("classes", Self::CLASSES),
        ("types", Self::TYPES),
    ];
    pub const NONE: Self = Self(0);
    pub const NUMBER_LITERALS: Self = Self(1);
    pub const OPTIONAL_CHAINS: Self = Self(1 << 14);
    pub const SHORT_FUNCTIONS: Self = Self(1 << 7);
    pub const SPREAD: Self = Self(1 << 4);
    pub const SWITCH: Self = Self(1 << 10);
    pub const TEMPLATES: Self = Self(1 << 1);
    pub const TERNARY: Self = Self(1 << 12);
    pub const TYPES: Self = Self(1 << 16);

    #[must_use]
    pub const fn contains(self, features: Self) -> bool {
        self.0 & features.0 == features.0
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(feature, _)| *feature == name)
            .map(|&(_, feature)| feature)
    }

    #[must_use]
    pub fn without_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        names
            .into_iter()
            .filter_map(Self::from_name)
            .fold(Self::ALL, Self::without)
    }

    #[must_use]
    pub const fn without(self, features: Self) -> Self {
        Self(self.0 & !features.0)
    }

    #[must_use]
    pub const fn intersection(self, features: Self) -> Self {
        Self(self.0 & features.0)
    }
}

impl BitOr for SyntaxFeatures {
    type Output = Self;

    fn bitor(self, features: Self) -> Self {
        Self(self.0 | features.0)
    }
}
