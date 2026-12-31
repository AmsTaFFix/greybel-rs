//! Inboxes list newest mail first; the address domain must match the account SMTP server.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    pub id: String,
    pub from: String,
    pub subject: String,
    /// Grey Hack `UserMail.Mail.messages[0]`.
    pub body: String,
    pub replies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MailAccount {
    pub address: String,
    pub password_hash: String,
    pub inbox: Vec<Email>,
}

impl MailAccount {}
