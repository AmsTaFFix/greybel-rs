mod mail;
mod npc;
mod smtp;

pub use mail::{Email, MailAccount};
pub use npc::{Npc, NpcEvent};
pub use smtp::SmtpFailure;
