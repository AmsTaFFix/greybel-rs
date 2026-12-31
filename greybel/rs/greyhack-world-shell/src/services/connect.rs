use greyhack_behaviour::{FileData, FileKind, LogAction, SSHD_CONFIG_PATH};
use greyhack_world_core::{ComputerId, LoginFailure, Result};
use greyhack_world_services::SshdConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceRequest<'a> {
    pub address: &'a str,
    pub port: u16,
    pub service: &'a str,
    pub user: &'a str,
    pub password: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptionScript {
    pub path: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encryption {
    pub message_flag: bool,
    pub encoder: EncryptionScript,
    pub decoder: EncryptionScript,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceOpenResult {
    Missing,
    Offline,
    Failure(LoginFailure),
    Connection {
        target: ComputerId,
        origin: String,
        failure: Option<LoginFailure>,
        encryption: Option<Encryption>,
    },
}

impl ConnectionService {
    pub async fn open_service(
        &self,
        source: ComputerId,
        prev_ip: &str,
        terminal_computers: &[ComputerId],
        request: &ServiceRequest<'_>,
    ) -> Result<ServiceOpenResult> {
        if self
            .networks
            .topology
            .find_computer(source)
            .await?
            .is_none()
        {
            return Ok(ServiceOpenResult::Missing);
        }

        if !self
            .networks
            .reach
            .is_network_active(source, terminal_computers)
            .await?
        {
            return Ok(ServiceOpenResult::Offline);
        }

        let ServiceRequest {
            address,
            port,
            service,
            user,
            password,
        } = *request;
        let handshake = match self
            .networks
            .connect
            .connect_service_handshake(
                source,
                address,
                port,
                service,
                user,
                password,
                terminal_computers,
            )
            .await?
        {
            Ok(handshake) => handshake,
            Err(failure) => return Ok(ServiceOpenResult::Failure(failure)),
        };
        let origin = self.networks.topology.read_public_ip(source).await?;

        if handshake.result.is_ok() {
            self.computers
                .logs
                .write_open_log(handshake.target, &origin, port)
                .await?;
        }

        let failure = handshake.result.err();
        let encryption = self.resolve_encryption(handshake.target).await?;

        if encryption.is_some() {
            return Ok(ServiceOpenResult::Connection {
                target: handshake.target,
                origin,
                failure,
                encryption,
            });
        }

        self.sniffers
            .record_service_packet(source, handshake.target, address, port, user, password)
            .await?;

        if failure.is_none() {
            self.computers
                .logs
                .write_bounce_logs(prev_ip, port, source, handshake.target)
                .await?;
            self.traces.trace_connection(handshake.target).await?;
        }

        Ok(ServiceOpenResult::Connection {
            target: handshake.target,
            origin,
            failure,
            encryption: None,
        })
    }

    pub async fn retry_service_login(
        &self,
        source: ComputerId,
        terminal_computers: &[ComputerId],
        request: &ServiceRequest<'_>,
    ) -> Result<Option<LoginFailure>> {
        let origin = self.networks.topology.read_public_ip(source).await?;
        let ServiceRequest {
            address,
            port,
            service,
            user,
            password,
        } = *request;

        Ok(
            match self
                .networks
                .connect
                .connect_service_handshake(
                    source,
                    address,
                    port,
                    service,
                    user,
                    password,
                    terminal_computers,
                )
                .await?
            {
                Ok(handshake) => {
                    if handshake.result.is_ok() {
                        self.computers
                            .logs
                            .write_open_log(handshake.target, &origin, port)
                            .await?;
                    }

                    handshake.result.err()
                }
                Err(failure) => Some(failure),
            },
        )
    }

    pub async fn finish_encrypted_login(
        &self,
        (source, prev_ip): (ComputerId, &str),
        target: ComputerId,
        request: &ServiceRequest<'_>,
        encoded_password: &str,
        has_failure: bool,
    ) -> Result<()> {
        if !encoded_password.is_empty() {
            self.sniffers
                .record_encrypted_service_packet(
                    source,
                    target,
                    request.address,
                    request.port,
                    request.user,
                    encoded_password,
                )
                .await?;
        }

        if !has_failure {
            self.computers
                .logs
                .write_bounce_logs(prev_ip, request.port, source, target)
                .await?;
            self.traces.trace_connection(target).await?;
        }

        Ok(())
    }

    pub async fn trace_shell(
        &self,
        computer: ComputerId,
        bounces: u32,
        terminal: u64,
    ) -> Result<bool> {
        self.traces
            .trace_action(computer, bounces, LogAction::Shell, terminal)
            .await
    }
}

impl ConnectionService {
    pub async fn resolve_encryption(&self, target: ComputerId) -> Result<Option<Encryption>> {
        let Some(config_file) = self
            .files
            .lookup
            .find_file(target, SSHD_CONFIG_PATH, true)
            .await?
        else {
            return Ok(None);
        };
        let Some(config_data) = config_file.data().filter(|data| !data.is_binary()) else {
            return Ok(None);
        };
        let Some(config) = SshdConfig::parse(&config_data.content)
            .filter(|config| !config.path_enc.is_empty() && !config.path_dec.is_empty())
        else {
            return Ok(None);
        };
        let (Some(encode_file), Some(decode_file)) = (
            self.files
                .lookup
                .find_file(target, &config.path_enc, true)
                .await?,
            self.files
                .lookup
                .find_file(target, &config.path_dec, true)
                .await?,
        ) else {
            return Ok(None);
        };
        let Some(encoder_data) = encode_file.data().filter(|data| !FileData::is_binary(data))
        else {
            return Ok(None);
        };
        let Some(decoder_data) = decode_file
            .data()
            .filter(|data| data.kind == FileKind::Program)
        else {
            return Ok(None);
        };

        Ok(Some(Encryption {
            message_flag: config.message_encrypted_conn,
            encoder: EncryptionScript {
                path: config.path_enc,
                source: encoder_data.content.clone(),
            },
            decoder: EncryptionScript {
                path: config.path_dec,
                source: decoder_data.content.clone(),
            },
        }))
    }
}

pub struct ConnectionService {
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) traces: greyhack_world_modules::Dep<greyhack_world_traces::TraceService>,
    pub(crate) sniffers: greyhack_world_modules::Dep<greyhack_world_intrusion::SnifferService>,
}

impl ConnectionService {
    pub(crate) fn new(
        computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
        files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
        networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
        traces: greyhack_world_modules::Dep<greyhack_world_traces::TraceService>,
        sniffers: greyhack_world_modules::Dep<greyhack_world_intrusion::SnifferService>,
    ) -> Self {
        Self {
            computers,
            files,
            networks,
            traces,
            sniffers,
        }
    }
}
