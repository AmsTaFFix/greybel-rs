use greyhack_world_core::ComputerId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReverseShell {
    pub computer: ComputerId,
    pub port: u16,
    pub user: String,
    pub pid: u32,
    /// Rebooting its computer after creation breaks the shell.
    pub creation_second: u64,
}
