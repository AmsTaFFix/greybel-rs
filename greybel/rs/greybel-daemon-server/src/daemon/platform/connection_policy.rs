use crate::protocol::server::DaemonInfo;

pub trait ConnectionPolicy {
    fn authorizes(&self, token: &str) -> bool;

    fn info(&self) -> DaemonInfo;
}
