use duplex_channel::HandlerError;

use crate::protocol::DoctorFailure;

impl TryFrom<HandlerError> for DoctorFailure {
    type Error = HandlerError;

    fn try_from(error: HandlerError) -> Result<Self, HandlerError> {
        Ok(Self::Failure {
            message: error.to_string(),
        })
    }
}
