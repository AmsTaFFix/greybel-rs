use std::time::Duration;

use crate::base::refusal::{Refusal, RuleResult};

pub const DEFAULT_MAIL_DOMAIN: &str = "domain-default.com";

#[must_use]
pub fn create_npc_mail_address(name: &str, domain: &str, attempt: u32) -> String {
    if attempt == 0 {
        format!("{name}@{domain}")
    } else {
        format!("{name}{attempt}@{domain}")
    }
}

pub const MAX_MAIL_ADDRESS: usize = 64;
pub const MAX_MAIL_SUBJECT: usize = 128;
pub const MAX_MAIL_MESSAGE: usize = 2500;
pub const MAIL_PREVIEW: usize = 125;
pub const META_MAIL_COOLDOWN: Duration = Duration::from_secs(2);

pub fn check_mail(to: &str, subject: &str, message: &str) -> RuleResult {
    let length = |text: &str| text.encode_utf16().count();
    let has_name = to.split_once('@').is_some_and(|(name, _)| !name.is_empty());

    if !has_name || length(to) > MAX_MAIL_ADDRESS {
        Err(Refusal::InvalidMailAddress)
    } else if length(subject) > MAX_MAIL_SUBJECT {
        Err(Refusal::MailSubjectTooLong)
    } else if length(message) > MAX_MAIL_MESSAGE {
        Err(Refusal::MailMessageTooLong)
    } else {
        Ok(())
    }
}
