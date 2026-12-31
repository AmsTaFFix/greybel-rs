use greyhack_behaviour::SSHD_CONFIG_PATH;
use greyhack_world_core::{ComputerId, Result};
use greyhack_world_services::{DEFAULT_ENCODE_PATH, SshdConfig};

use crate::{SnifferPacket, SnifferService};

pub(crate) struct LoginPacket<'a> {
    source: ComputerId,
    destination: ComputerId,
    address: &'a str,
    port: u16,
    user: &'a str,
    password: &'a str,
}

impl<'a> LoginPacket<'a> {
    const fn new(
        source: ComputerId,
        destination: ComputerId,
        address: &'a str,
        port: u16,
        user: &'a str,
        password: &'a str,
    ) -> Self {
        Self {
            source,
            destination,
            address,
            port,
            user,
            password,
        }
    }
}

impl SnifferService {
    pub async fn record_packet(
        &self,
        source: ComputerId,
        destination: ComputerId,
        address: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<()> {
        self.record_packet_impl(
            LoginPacket::new(source, destination, address, port, user, password),
            None,
        )
        .await
    }

    pub async fn record_service_packet(
        &self,
        source: ComputerId,
        destination: ComputerId,
        address: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<()> {
        self.record_packet_impl(
            LoginPacket::new(source, destination, address, port, user, password),
            Some(false),
        )
        .await
    }

    pub async fn record_encrypted_service_packet(
        &self,
        source: ComputerId,
        destination: ComputerId,
        address: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<()> {
        self.record_packet_impl(
            LoginPacket::new(source, destination, address, port, user, password),
            Some(true),
        )
        .await
    }
}

impl SnifferService {
    pub(crate) async fn record_packet_impl(
        &self,
        packet: LoginPacket<'_>,
        encryption: Option<bool>,
    ) -> Result<()> {
        let LoginPacket {
            source,
            destination,
            address,
            port,
            user,
            password,
        } = packet;
        let path = self
            .resolve_login_path(source, destination, address)
            .await?;
        let sniffers = self.find_sniffers_on_path(&path).await?;

        if sniffers.is_empty() {
            return Ok(());
        }

        let encoder = match encryption {
            Some(true) => {
                let path = self
                    .files
                    .lookup
                    .read_content(destination, SSHD_CONFIG_PATH, true)
                    .await?
                    .and_then(|content| SshdConfig::parse(&content))
                    .map_or_else(|| DEFAULT_ENCODE_PATH.to_owned(), |config| config.path_enc);

                self.files
                    .lookup
                    .read_content(destination, &path, true)
                    .await?
            }
            Some(false) | None => {
                self.files
                    .lookup
                    .read_content(destination, DEFAULT_ENCODE_PATH, true)
                    .await?
            }
        };
        let source = match self.computers.find_computer(source).await? {
            Some(computer) => format!(
                "{}/{}",
                self.networks.topology.read_public_ip(computer.id).await?,
                computer.local_ip
            ),
            None => String::new(),
        };
        let packet = SnifferPacket {
            source,
            destination: address.to_owned(),
            protocol: port.to_string(),
            user: user.to_owned(),
            password: password.to_owned(),
            has_encryption: encryption.unwrap_or_else(|| encoder.is_some()),
            encoder,
        };

        self.capture(&sniffers, &packet).await
    }
}
