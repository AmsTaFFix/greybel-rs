#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConversationMail {
    pub user: String,
    /// Game text key of the conversation lines.
    pub conversation: String,
    pub recipient: String,
}
