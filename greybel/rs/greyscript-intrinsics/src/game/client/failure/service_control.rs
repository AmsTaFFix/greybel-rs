use crate::protocol::ServiceControlFailure;

pub(super) fn format_service_control_failure(
    intrinsic: &str,
    failure: ServiceControlFailure,
) -> &'static str {
    match (failure, intrinsic) {
        (ServiceControlFailure::RootOnly, _) => "Denied. Only root user can install this service.",
        (ServiceControlFailure::RouterHttp, "start_service") => {
            "Error. It is not possible to manually start this service on routers."
        }
        (ServiceControlFailure::RouterHttp, "stop_service") => {
            "Error. It is not possible to manually stop this service on routers."
        }
        (ServiceControlFailure::RouterHttp, _) => {
            "Error. It is not possible to install this service on routers."
        }
    }
}
