use greyhack_behaviour::{JobRole, WorkPerformance};

/// Mail-generation view of Grey Hack `NpcInfo`.
#[derive(Debug, Clone)]
pub(crate) struct Colleague {
    /// Grey Hack `NpcInfo.GetSurname`; the key of `NetworkLan.npcInfos`.
    pub surname: String,
    /// Grey Hack `NpcInfo.GetName`.
    pub first_name: String,
    /// Grey Hack `NpcInfo.GetMailAddress`.
    pub address: String,
    pub job_role: JobRole,
    pub work_performance: WorkPerformance,
}
