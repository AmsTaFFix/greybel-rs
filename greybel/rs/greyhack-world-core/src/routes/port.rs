//! Programs read captured port data directly, so no operations are registered (`PortIntrinsics`).

use greyhack_world_programs::protocol;

use crate::Port;

#[must_use]
pub fn convert_port(port: &Port, lan_ip: &str) -> protocol::Port {
    protocol::Port {
        number: port.number,
        internal_port: port.number,
        service: port.service.name().to_owned(),
        version: port.version.clone(),
        lan_ip: lan_ip.to_owned(),
        closed: port.closed,
        visible: port.visible,
    }
}
