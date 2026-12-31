use greyhack_world_core::PersonId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CtfAccount {
    pub person: PersonId,
    pub user: String,
    pub password_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CtfPlayer {
    pub event: String,
    pub person: PersonId,
    pub mail_user: String,
    pub bank_user: String,
    pub completed_flag: bool,
    pub quality_rate: i64,
    pub difficulty_rate: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CtfEvent {
    pub name: String,
    pub creator: PersonId,
    pub user: String,
    pub password_hash: String,
    pub description: String,
    pub public_address: String,
    pub creator_name: String,
    pub mail_content: String,
    pub creator_bank_user: String,
    pub quality_rank: i64,
    pub difficulty_rank: i64,
    pub num_votes: i64,
    pub rated_flag: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CtfFailure {
    InvalidScore,
    UnknownEvent,
    Incomplete,
    DuplicateScore,
    OwnEvent,
}
