use std::collections::BTreeSet;

/// A group of tools that a server lists together. The game tools aren't one: `allow_game` adds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Toolset {
    Code,
    Build,
    Run,
    Session,
    World,
    Setup,
}

impl Toolset {
    pub const ALL: [Self; 6] = [
        Self::Code,
        Self::Build,
        Self::Run,
        Self::Session,
        Self::World,
        Self::Setup,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::Build => "build",
            Self::Run => "run",
            Self::Session => "session",
            Self::World => "world",
            Self::Setup => "setup",
        }
    }
}

/// The toolsets a server lists; the default omits the run and session tools, whose schemas take most of a client's
/// context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolSelection {
    sets: BTreeSet<Toolset>,
}

impl ToolSelection {
    pub const DEFAULT_SETS: [Toolset; 4] = [
        Toolset::Code,
        Toolset::Build,
        Toolset::World,
        Toolset::Setup,
    ];

    #[must_use]
    pub fn all() -> Self {
        Toolset::ALL.into_iter().collect()
    }

    #[must_use]
    pub fn contains(&self, set: Toolset) -> bool {
        self.sets.contains(&set)
    }

    pub fn sets(&self) -> impl Iterator<Item = Toolset> + '_ {
        self.sets.iter().copied()
    }

    pub fn absent_sets(&self) -> impl Iterator<Item = Toolset> + '_ {
        Toolset::ALL
            .into_iter()
            .filter(|set| !self.sets.contains(set))
    }
}

impl Default for ToolSelection {
    fn default() -> Self {
        Self::DEFAULT_SETS.into_iter().collect()
    }
}

impl FromIterator<Toolset> for ToolSelection {
    fn from_iter<I: IntoIterator<Item = Toolset>>(sets: I) -> Self {
        Self {
            sets: sets.into_iter().collect(),
        }
    }
}
