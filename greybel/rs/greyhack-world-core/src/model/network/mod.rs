use greyhack_behaviour::NetworkKind;

pub mod failure;
pub mod router;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NetworkId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Network {
    pub id: NetworkId,
    pub kind: NetworkKind,
    /// Restorable by the administrator; fixed-size generated networks have no plan (`NetworkLan`).
    pub has_plan: bool,
    /// Rejects all connections (`NetworkLan.disabledNetwork`).
    pub inactive: bool,
    /// Grey Hack `RouterConfigOS.isHomeNetwork`.
    pub home: bool,
    /// Index into [`greyhack_behaviour::NET_SPEEDS`] (`NetworkLan.netSpeed`).
    pub net_speed: u8,
}
