use greyhack_world_core::{CoinId, ComputerId};
use greyhack_world_effects::WorkId;

#[derive(Debug, Default)]
pub struct MineJobReport {
    pub errors: Vec<MineJobFailure>,
}

#[derive(Debug, Default)]
pub struct MineJobState {
    pub work: Option<WorkId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MineJob {
    pub id: WorkId,
    pub coin: CoinId,
    pub subwallet: String,
    pub computer: ComputerId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MineJobFailure {
    ComputerUnavailable,
    MissingCoin,
    ExhaustedSupply(String),
    MissingSubwallet,
    SecondMineJob,
    DamagedGpu,
    CorruptedGpu,
}
