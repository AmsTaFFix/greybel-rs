/// Grey Hack `UserMail.RecibirMail`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Delivery {
    pub to: String,
    /// Grey Hack `Mail.otherMail`.
    pub counterparty_address: String,
    pub subject: String,
    pub text: String,
    /// Grey Hack `isSending`; sent text starts with `> `.
    pub is_outbound: bool,
}
