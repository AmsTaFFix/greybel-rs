/// Grey Hack `ItemsWorldGen.AddNpcConvMail`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissionMail {
    pub title: String,
    /// The address of the other party (`BuildMissionMailAddress`).
    pub counterparty_address: String,
    /// Whether the counterparty writes first (`MailConversItem.useNetworkNpcSender`).
    pub is_counterparty_sender: bool,
    /// The messages after tag resolution, each with whether the sender line (0) or the receiver line (1) speaks.
    pub lines: Vec<(u8, String)>,
}
