use greyhack_behaviour::{Refusal, check_mail};
use greyhack_world_assets::GameTextTable;
use greyhack_world_core::Result;

use crate::{Email, Mail};

/// Grey Hack `MetaMailIntrinsics.send` failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendMailFailure {
    /// The sender has no address.
    NoAccount,
    /// The sender account was deleted after the mail object was created.
    Missing,
    Refusal(Refusal),
    /// The sender's account belongs to a dead or fired NPC.
    AccountInactive,
    /// The recipient account does not exist.
    Undeliverable,
    RecipientInBlacklist,
    BlockedPlayers,
    BlockedNpcs,
}

/// Grey Hack `HelperScript.HelperMailUser.RefreshAccount` failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailRefusal {
    Missing,
    /// The account belongs to a dead or fired NPC.
    AccountInactive,
}

impl Mail {
    pub async fn refresh_mail(&self, address: &str) -> Result<Result<Vec<Email>, MailRefusal>> {
        if self.rows.mail_account(address).await?.is_none() {
            return Ok(Err(MailRefusal::Missing));
        }

        if self.is_mail_disabled(address).await? {
            return Ok(Err(MailRefusal::AccountInactive));
        }

        Ok(Ok(self.rows.inbox(address).await?))
    }

    pub async fn deliver_mail(
        &self,
        to: &str,
        from: &str,
        subject: &str,
        body: &str,
    ) -> Result<Option<String>> {
        if self.rows.mail_account(to).await?.is_none() {
            return Ok(None);
        }

        // Grey Hack `PlayerUtils.SendMail` loads the recipient, which generates its NPC mails first.
        self.generate_npc_mail(to).await?;

        Ok(Some(self.rows.insert_email(to, from, subject, body).await?))
    }

    pub async fn delete_mail(&self, address: &str, id: &str) -> Result<bool> {
        self.rows.remove_email(address, id).await
    }

    pub async fn delete_mails(&self, address: &str, ids: &[String]) -> Result<bool> {
        let mut has_deletion = false;

        for id in ids {
            if self.delete_mail(address, id).await? {
                has_deletion = true;
            }
        }

        Ok(has_deletion)
    }

    pub async fn clear_inbox(&self, address: &str) -> Result<()> {
        self.rows.clear_inbox(address).await
    }

    pub async fn send_mail(
        &self,
        from: &str,
        to: &str,
        subject: &str,
        message: &str,
    ) -> Result<std::result::Result<(), SendMailFailure>> {
        if from.is_empty() {
            return Ok(Err(SendMailFailure::NoAccount));
        }

        if self.rows.mail_account(from).await?.is_none() {
            return Ok(Err(SendMailFailure::Missing));
        }

        if let Err(refusal) = check_mail(to, subject, message) {
            return Ok(Err(SendMailFailure::Refusal(refusal)));
        }

        // Grey Hack `PlayerUtils.SendMail` loads the sender with `requireActiveAccount`.
        if self.is_mail_account_disabled(from).await? {
            return Ok(Err(SendMailFailure::AccountInactive));
        }

        if let Some(recipient) = self.spam_config(to).await?
            && !recipient.player_pc_id.is_empty()
        {
            if recipient.blacklist.iter().any(|address| address == from) {
                return Ok(Err(SendMailFailure::RecipientInBlacklist));
            }

            if recipient.filter == 0 {
                return Ok(Err(SendMailFailure::BlockedPlayers));
            }

            let sender_is_npc = self
                .spam_config(from)
                .await?
                .is_none_or(|sender| sender.player_pc_id.is_empty());

            if recipient.filter == 1 && sender_is_npc {
                return Ok(Err(SendMailFailure::BlockedNpcs));
            }
        }

        Ok(
            if self
                .deliver_mail(to, from, subject, message)
                .await?
                .is_some()
            {
                Ok(())
            } else {
                Err(SendMailFailure::Undeliverable)
            },
        )
    }

    pub async fn add_conversation_mail(
        &self,
        address: &str,
        conversation: &str,
        recipient_user: &str,
        zero_day_ip: &str,
    ) -> Result<()> {
        #[derive(serde::Deserialize)]
        struct Line {
            #[serde(rename = "idNpc")]
            speaker: u8,
            text: String,
        }

        let Some(lines) = GameTextTable::english()
            .get(conversation)
            .and_then(|text| serde_json::from_str::<Vec<Line>>(text).ok())
        else {
            return Ok(());
        };
        let mut email_id = None;

        for line in lines {
            let speaker = match line.speaker {
                0 => address,
                1 => recipient_user,
                _ => return Ok(()),
            };
            // Grey Hack `HelperConversation.ResolveText` substitutes ZeroDaySystem state.
            let message = line.text.replace("$IP_ZERODAY", zero_day_ip);
            let body = if speaker == address {
                format!("> {message}")
            } else {
                message
            };

            match &email_id {
                None => {
                    email_id = Some(
                        self.rows
                            .insert_email(address, speaker, "RE: stuff", &body)
                            .await?,
                    );
                }
                Some(email_id) => {
                    self.rows.insert_reply(address, email_id, &body).await?;
                }
            }
        }

        Ok(())
    }
}
