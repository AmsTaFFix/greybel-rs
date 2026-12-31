use crate::SceneKind;

impl SceneKind {
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Level => "level",
            Self::Space => "space",
        }
    }

    #[must_use]
    pub fn describe_kinds(kinds: &[Self]) -> String {
        kinds
            .iter()
            .map(|kind| kind.describe())
            .collect::<Vec<_>>()
            .join(" or ")
    }
}
