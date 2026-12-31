pub mod server {
    pub use crate::bindings::daemon_provider::*;
}

pub mod client {
    pub use crate::bindings::daemon_client::*;
}

pub mod host {
    pub use crate::bindings::daemon_host_provider::*;
}

pub mod admin {
    pub use crate::bindings::daemon_host_client::*;
}

pub mod supervisor {
    pub use crate::bindings::task_provider::*;
}

pub mod program {
    pub use crate::bindings::task_client::*;
}
