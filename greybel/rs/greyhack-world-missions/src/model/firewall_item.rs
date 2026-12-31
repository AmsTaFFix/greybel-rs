/// `HwFirewallRule.Action`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirewallAction {
    Allow,
    Deny,
}

/// Grey Hack `HwFirewallRule.Rule.Status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirewallMatch {
    Any,
    Single,
}

/// Grey Hack `MissionConfig.FirewallItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirewallItem {
    pub action: FirewallAction,
    pub status_port: FirewallMatch,
    pub port: i32,
    pub status_source_ip: FirewallMatch,
    pub pc_index_source_ip: i32,
    pub status_dest_ip: FirewallMatch,
    pub pc_index_dest_ip: i32,
}
