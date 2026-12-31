use greyhack_behaviour::{LibraryKind, Requirement, Reward};

#[derive(Debug, Clone, PartialEq)]
pub struct Weakness {
    pub remote: bool,
    pub unsec_value: String,
    pub details: String,
    pub requirements: Vec<Requirement>,
    pub reward: Reward,
    /// `guest`, `normal_user`, or `root`.
    pub user: String,
    pub required_lib: Option<LibraryKind>,
    pub req_lib_version: String,
    pub metaxploit_version: String,
    pub num_register_users: u32,
    pub num_port_forward: u32,
    pub num_conn_gateway: u32,
    pub path_exist: String,
    pub random_path: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemoryZone {
    pub address: String,
    pub hide: bool,
    pub weaknesses: Vec<Weakness>,
}

/// Shared by identical files, ports, and router kernels.
#[derive(Debug, Clone, PartialEq)]
pub struct Library {
    pub kind: LibraryKind,
    pub version: String,
    pub zones: Vec<MemoryZone>,
}

impl Library {
    #[must_use]
    pub fn name(&self) -> String {
        self.kind.file_name()
    }

    #[must_use]
    pub fn weakness(&self, address: &str, unsec_value: &str) -> Option<&Weakness> {
        self.zones
            .iter()
            .find(|zone| zone.address == address)?
            .weaknesses
            .iter()
            .find(|weakness| weakness.unsec_value == unsec_value)
    }
}
