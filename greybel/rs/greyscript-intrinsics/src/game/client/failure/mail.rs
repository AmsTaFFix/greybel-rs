use super::computer::COMPUTER_UNAVAILABLE;
use super::connection::read_inactive_account_text;
use crate::protocol::MailFailure;

pub(super) fn format_mail_failure(intrinsic: &str, failure: MailFailure) -> String {
    match failure {
        MailFailure::NoInternet => format!("{intrinsic}: No internet access."),
        MailFailure::ComputerUnavailable => COMPUTER_UNAVAILABLE.to_owned(),
        MailFailure::WrongCredentials => {
            "Unable to login into account. Wrong user or password.".to_owned()
        }
        MailFailure::AccountInactive => read_inactive_account_text(),
        MailFailure::RefreshFailed => "MetaMail: Unable to refresh mail account.".to_owned(),
        MailFailure::NoAccount => "send: Unable to access mail account.".to_owned(),
        MailFailure::NotDelivered => "Mail not delivered".to_owned(),
        MailFailure::RecipientInBlacklist => {
            "The email couldn't be sent. The recipient has blocked this email address.".to_owned()
        }
        MailFailure::BlockedPlayers => {
            "The email couldn't be sent. The recipient has blocked emails sent by other players.".to_owned()
        }
        MailFailure::BlockedNpcs => {
            "The email couldn't be sent. The recipient has blocked emails sent by other players using npcs accounts.".to_owned()
        }
    }
}
