use greyhack_world_core::{Node, RouterId};

#[derive(Debug, Clone, PartialEq)]
pub enum NetUseSession {
    Router { router: RouterId, address: String },
    Service(Box<Node>),
}
