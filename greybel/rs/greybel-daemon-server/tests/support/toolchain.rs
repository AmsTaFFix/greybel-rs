use greybel_daemon_server::protocol::client::ToolchainRequest;

pub fn create_toolchain_request(version: &str, requirement: Option<&str>) -> ToolchainRequest {
    ToolchainRequest {
        version: version.to_owned(),
        requirement: requirement.map(str::to_owned),
    }
}
