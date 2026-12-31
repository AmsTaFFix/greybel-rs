use crate::protocol::CtfFailure;

pub(super) const fn format_ctf_failure(failure: CtfFailure) -> &'static str {
    match failure {
        CtfFailure::NoAccount => "reset_ctf_password: you do not have a registered CTF account",
        CtfFailure::InvalidScore => "Invalid score",
        CtfFailure::UnknownEvent => "Event not found",
        CtfFailure::Incomplete => "You have to complete the mission to be able to rate it",
        CtfFailure::RepeatScore => "You have already rated this mission",
        CtfFailure::OwnEvent => "You can't rate your own events",
    }
}
