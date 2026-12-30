use greyhack_behaviour::find_forbidden_param_token;
use greyhack_world_core::routes::require_connection;
use greyhack_world_core::{Access, ComputerId};

use crate::routes::protocol::{
    Failure, IntoProtocol, LoginFailure, ScriptFailure, ShellCompleteEncryptedLogin, ShellFailure,
    SourceFile,
};
use crate::routes::{OperationError, Result};
use crate::{Encryption, EncryptionScript, ServiceOpenResult, ServiceRequest};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceAccess {
    Failure(Failure),
    Shell(Access),
    Encryption {
        access: Access,
        message_flag: bool,
        failure: Option<LoginFailure>,
        encoder: SourceFile,
        decoder: SourceFile,
    },
}

pub struct ServiceLogin<'a> {
    pub address: Option<&'a str>,
    pub port: Option<i32>,
    pub user: Option<&'a str>,
    pub password: Option<&'a str>,
    pub service: Option<&'a str>,
}

pub async fn connect_service(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    shell: &Access,
    terminal_computers: &[ComputerId],
    login: &ServiceLogin<'_>,
) -> Result<ServiceAccess> {
    require_connection(world, terminal_computers).await?;

    let (Some(address), Some(port), Some(user), Some(password), Some(service)) = (
        login.address,
        login.port,
        login.user,
        login.password,
        login.service,
    ) else {
        return Err(OperationError::Script(ScriptFailure::InvalidArguments));
    };

    if address.is_empty() {
        return Err(OperationError::Script(ScriptFailure::InvalidArguments));
    }

    if let Some(forbidden_token) = find_forbidden_param_token(password) {
        return Ok(ServiceAccess::Failure(Failure::Shell(
            ShellFailure::InvalidPasswordCharacter(forbidden_token.to_owned()),
        )));
    }

    let request = ServiceRequest {
        address,
        port: u16::try_from(port).unwrap_or(0),
        service,
        user,
        password,
    };
    let (target, origin, failure, encryption) = match world
        .module::<crate::ShellModule>()
        .connections
        .open_service(shell.computer, &shell.prev_ip, terminal_computers, &request)
        .await?
    {
        ServiceOpenResult::Missing => {
            return Ok(ServiceAccess::Failure(Failure::Shell(
                ShellFailure::ComputerUnavailable,
            )));
        }
        ServiceOpenResult::Offline => return Err(OperationError::Script(ScriptFailure::NoAccess)),
        ServiceOpenResult::Failure(failure) => {
            return Ok(ServiceAccess::Failure(Failure::Login(
                failure.into_protocol(),
            )));
        }
        ServiceOpenResult::Connection {
            target,
            origin,
            failure,
            encryption,
        } => (
            target,
            origin,
            failure.map(IntoProtocol::into_protocol),
            encryption,
        ),
    };
    let access = Access {
        computer: target,
        user: user.to_owned(),
        ftp: service.eq_ignore_ascii_case("ftp"),
        prev_ip: resolve_previous_address(shell, target, origin),
        bounces: shell.bounces + 1,
    };

    if let Some(Encryption {
        message_flag,
        encoder,
        decoder,
    }) = encryption
    {
        return Ok(ServiceAccess::Encryption {
            access,
            message_flag,
            failure,
            encoder: to_source_file(encoder),
            decoder: to_source_file(decoder),
        });
    }

    Ok(match failure {
        Some(failure) => ServiceAccess::Failure(Failure::Login(failure)),
        None => ServiceAccess::Shell(access),
    })
}

fn to_source_file(script: EncryptionScript) -> SourceFile {
    SourceFile {
        path: script.path,
        source: script.source,
    }
}

pub async fn complete_encrypted_login(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    source: &Access,
    target: &Access,
    terminal_computers: &[ComputerId],
    login: &ShellCompleteEncryptedLogin<'_>,
) -> Result<std::result::Result<Access, LoginFailure>> {
    let origin = world
        .module::<greyhack_world_core::CoreModule>()
        .networks
        .topology
        .read_public_ip(source.computer)
        .await?;
    let request = ServiceRequest {
        address: &login.address,
        port: login.port,
        service: &login.service,
        user: &login.user,
        password: &login.password,
    };
    let failure = if login.decoded_password == login.password {
        login.failure.clone()
    } else {
        world
            .module::<crate::ShellModule>()
            .connections
            .retry_service_login(
                source.computer,
                terminal_computers,
                &ServiceRequest {
                    password: &login.decoded_password,
                    ..request
                },
            )
            .await?
            .map(IntoProtocol::into_protocol)
    };

    world
        .module::<crate::ShellModule>()
        .connections
        .finish_encrypted_login(
            (source.computer, &source.prev_ip),
            target.computer,
            &request,
            &login.encoded_password,
            failure.is_some(),
        )
        .await?;

    Ok(match failure {
        Some(failure) => Err(failure),
        None => Ok(Access {
            computer: target.computer,
            user: login.user.to_string(),
            ftp: login.service.eq_ignore_ascii_case("ftp"),
            prev_ip: resolve_previous_address(source, target.computer, origin),
            bounces: source.bounces + 1,
        }),
    })
}

/// Grey Hack `PlayerUtils.ConnectService`: a connection to the same computer isn't a hop.
fn resolve_previous_address(source: &Access, target: ComputerId, origin: String) -> String {
    if source.computer == target {
        source.prev_ip.clone()
    } else {
        origin
    }
}
