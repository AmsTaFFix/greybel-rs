use greyhack_behaviour::NetworkAdmin;

/// Grey Hack `NetworkLan.GetAdminNpcInfo`.
#[derive(Debug, Clone)]
pub(crate) struct Administrator {
    pub surname: String,
    pub stats: NetworkAdmin,
}
