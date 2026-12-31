use greyhack_behaviour::LanFailure;
use greyhack_world_core::{ComputerId, NodeId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExploitReport {
    pub log: ExploitLog,
    pub outcome: ExploitOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExploitLog {
    Nothing,
    OutsideLib,
    MissingWeakness,
    ConnectionRefusal(LanFailure),
    Attack {
        library: Option<String>,
        result: AttackResult,
    },
    CrownShield,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttackResult {
    Unmet(UnmetRequirement),
    Reward {
        intercepted: bool,
        reward: AttackReward,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnmetRequirement {
    TargetMissing,
    MissingLibrary(String),
    OldLibrary {
        library: String,
        minimum: String,
        current: String,
    },
    TooFewUsers,
    TooFewPortForwards,
    TooFewGatewayConnections,
    RouterOnly,
    NoActiveUser,
    NoActiveRoot,
    NoGuest,
    MissingPath(String),
    OtherSubnet,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttackReward {
    NoUser,
    Privileges(String),
    MissingResource(String),
    InvalidLanAddress,
    MissingComputer(String),
    Credentials(String),
    NotAppliance,
    OverrideAlreadyOn,
    OverrideOn,
    NotPolice,
    TrafficOverride,
    NotRouter,
    FirewallOff,
    GuestPassword,
    InvalidPassword(String),
    LongPassword,
    PasswordChange(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExploitOutcome {
    NoEffect,
    DisabledNetwork,
    Success,
    Failure,
    Shell {
        computer: ComputerId,
        user: String,
    },
    Computer {
        computer: ComputerId,
        user: String,
    },
    File {
        computer: ComputerId,
        node: NodeId,
        path: String,
        user: String,
    },
}

pub(super) const fn create_report(log: ExploitLog, outcome: ExploitOutcome) -> ExploitReport {
    ExploitReport { log, outcome }
}

pub(super) fn create_attack_report(
    library: Option<String>,
    result: AttackResult,
    outcome: ExploitOutcome,
) -> ExploitReport {
    create_report(ExploitLog::Attack { library, result }, outcome)
}

pub(super) fn create_reward_report(
    library: Option<String>,
    has_interception: bool,
    reward: AttackReward,
    outcome: ExploitOutcome,
) -> ExploitReport {
    create_attack_report(
        library,
        AttackResult::Reward {
            intercepted: has_interception,
            reward,
        },
        outcome,
    )
}
