#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompanyAlign {
    #[default]
    None = 0,
    Good = 1,
    Bad = 2,
}

impl CompanyAlign {
    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::None),
            1 => Some(Self::Good),
            2 => Some(Self::Bad),
            _ => None,
        }
    }

    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub const fn game_name(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Good => "GOOD",
            Self::Bad => "BAD",
        }
    }
}
