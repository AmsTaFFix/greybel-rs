use greyhack_behaviour::AdminAbsence;
use greyhack_world_core::NetworkId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrownRankState {
    dirty: bool,
    next_evaluation: u64,
}

impl CrownRankState {
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn needs_evaluation(&mut self, now: u64) -> bool {
        std::mem::take(&mut self.dirty) || now >= self.next_evaluation
    }

    pub fn schedule(&mut self, next: u64, crown_day: Option<u64>) {
        self.next_evaluation = crown_day.map_or(next, |day| next.min(day));
    }
}

impl Default for CrownRankState {
    fn default() -> Self {
        Self {
            dirty: true,
            next_evaluation: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GuildId(pub(crate) u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guild {
    pub id: GuildId,
    pub name: String,
    pub bank_account: String,
    pub total_exp: u32,
    pub investment_perks: u32,
    pub admin_restore_perks: u32,
    pub has_crown: bool,
    pub crown_shield_public_ip: String,
    pub is_player_member: bool,
    pub is_player_owner: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildDraft {
    pub name: String,
    pub bank_account: String,
    pub total_exp: u32,
    pub investment_perks: u32,
    pub admin_restore_perks: u32,
    pub is_player_member: bool,
    pub is_player_owner: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuildFailure {
    NameInUse(String),
    AccountInUse(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrownShieldFailure {
    UnknownGuild(String),
    InvalidAddress,
    NoCrown,
    AlreadyActive,
    UnknownNetwork(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdminRestoreFailure {
    UnknownGuild(String),
    InvalidCompany,
    UnknownCompany,
    NonGuildCompany,
    OverLimit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stake {
    pub bank_account: String,
    pub shares: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuildAbsence {
    pub network: NetworkId,
    pub record: AdminAbsence,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CrownState {
    pub candidate: String,
    pub candidacy_start: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildLayout {
    pub draft: GuildDraft,
    pub admin_restore_off_ips: Vec<String>,
    pub has_crown: bool,
    pub crown_shield_public_ip: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanyLayout {
    pub public_ip: String,
    pub seed: i32,
    pub holders: Vec<(String, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuildsLayout {
    pub guilds: Vec<GuildLayout>,
    pub companies: Vec<CompanyLayout>,
    pub shields: Vec<(String, String)>,
}
