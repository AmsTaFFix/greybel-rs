use greyhack_behaviour::LibraryKind;

use crate::WeaknessReportFailure;
use crate::routes::Result;
use crate::routes::protocol::{AdminFailure, Failure, LibraryRelease, Outcome};

pub(super) async fn release_library_version(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    library: &str,
) -> Result<LibraryRelease> {
    let version = match LibraryKind::from_file_name(library) {
        Some(kind) => {
            world
                .module::<crate::LibraryModule>()
                .versions
                .release_library_version(kind)
                .await?
        }
        None => None,
    };

    Ok(match version {
        Some(version) => LibraryRelease::Released(version),
        None => LibraryRelease::Failure(Failure::Admin(AdminFailure::UnknownLibrary(
            library.to_owned(),
        ))),
    })
}

pub(super) async fn report_exploit(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    library: &str,
    zone: &str,
    unsec_value: &str,
) -> Result<Outcome> {
    Ok(
        match world
            .module::<crate::LibraryModule>()
            .versions
            .report_weakness(library, zone, unsec_value)
            .await?
        {
            Ok(()) => Outcome::True,
            Err(failure) => Outcome::Failure(Failure::Admin(match failure {
                WeaknessReportFailure::Unreportable => AdminFailure::UnreportableLibrary,
                WeaknessReportFailure::UnknownLibrary(library) => {
                    AdminFailure::UnknownLibrary(library)
                }
                WeaknessReportFailure::UnknownZone => AdminFailure::UnknownReportedZone,
                WeaknessReportFailure::UnknownValue { value, zone } => {
                    AdminFailure::UnknownReportedValue { value, zone }
                }
                WeaknessReportFailure::OutstandingReport => AdminFailure::ReportPending,
            })),
        },
    )
}
