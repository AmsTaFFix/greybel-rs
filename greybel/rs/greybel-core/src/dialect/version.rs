use crate::parser::{Precedence, PrecedenceTable};

/// `V1_6` pins upstream MiniScript commit `0d7a2d3`; `Latest` pins `b451031`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Version {
    V1_6,
    #[default]
    Latest,
}

impl Version {
    pub const ALL: [Self; 2] = [Self::V1_6, Self::Latest];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::V1_6 => "1.6",
            Self::Latest => "latest",
        }
    }

    #[must_use]
    pub fn precedence(self) -> PrecedenceTable {
        let table = PrecedenceTable::new(&[
            Precedence::Or,
            Precedence::And,
            Precedence::Not,
            Precedence::Isa,
            Precedence::Comparison,
            Precedence::AddSub,
            Precedence::MulDiv,
            Precedence::UnaryMinus,
            Precedence::New,
            Precedence::AddressOf,
            Precedence::Power,
            Precedence::Call,
        ]);

        match self {
            Self::V1_6 => table,
            Self::Latest => table.swap(Precedence::Power, Precedence::AddressOf),
        }
    }

    #[must_use]
    pub const fn shorthand_else_if(self) -> bool {
        matches!(self, Self::Latest)
    }

    #[must_use]
    pub const fn return_before_else(self) -> bool {
        matches!(self, Self::Latest)
    }

    #[must_use]
    pub const fn reports_break_as_unmatched_block(self) -> bool {
        matches!(self, Self::V1_6)
    }

    #[must_use]
    pub const fn has_shorthand_if_hints(self) -> bool {
        matches!(self, Self::Latest)
    }

    #[must_use]
    pub const fn compound_assignments(self) -> bool {
        matches!(self, Self::Latest)
    }

    #[must_use]
    pub const fn terminates_strings_at_line_break(self) -> bool {
        matches!(self, Self::Latest)
    }
}
