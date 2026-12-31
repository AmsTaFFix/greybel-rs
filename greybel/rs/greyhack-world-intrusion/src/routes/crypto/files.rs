use greyhack_world_core::Access;

use crate::CryptoFailure;
use crate::routes::Result;
use crate::routes::protocol::{IntoProtocol as _, Outcome};

pub(super) fn to_file_outcome(result: Option<std::result::Result<(), CryptoFailure>>) -> Outcome {
    match result {
        None => Outcome::Null,
        Some(Ok(())) => Outcome::True,
        Some(Err(failure)) => Outcome::Failure(failure.into_protocol()),
    }
}

pub(super) async fn encrypt(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    access: &Access,
    path: &str,
    password: &str,
) -> Result<Outcome> {
    Ok(to_file_outcome(
        world
            .module::<crate::IntrusionModule>()
            .crypto
            .encrypt_file(access.computer, &access.user, path, password)
            .await?,
    ))
}

pub(super) async fn decrypt(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    access: &Access,
    path: &str,
    password: &str,
) -> Result<Outcome> {
    Ok(to_file_outcome(
        world
            .module::<crate::IntrusionModule>()
            .crypto
            .decrypt_file(access.computer, &access.user, path, password)
            .await?,
    ))
}

pub(super) async fn is_encrypted(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    access: &Access,
    path: &str,
) -> Result<Outcome> {
    Ok(
        match world
            .module::<crate::IntrusionModule>()
            .crypto
            .is_file_encrypted(access.computer, &access.user, path)
            .await?
        {
            None => Outcome::Null,
            Some(Ok(has_encryption)) => has_encryption.into_protocol(),
            Some(Err(failure)) => Outcome::Failure(failure.into_protocol()),
        },
    )
}
