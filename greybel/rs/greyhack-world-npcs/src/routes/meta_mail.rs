//! Grey Hack `MetaMailIntrinsics`.

use greyhack_world_core::ComputerId;
use greyhack_world_economy::Connectivity;
use greyhack_world_router::RouteTable;

use crate::objects::{MailRef, ObjectTableExt};
use crate::routes::Result;
use crate::routes::protocol::{
    Email, Failure, InboxContent, IntoProtocol as _, MailDraft, MailFailure, MailRead, MailReads,
    MetaMailDelete, MetaMailDeleteAll, MetaMailFetch, MetaMailRead, MetaMailSend, Outcome,
};
use crate::{MailRefusal, SendMailFailure};

pub(crate) fn register<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &RouteTable,
) {
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: MetaMailFetch| {
            let world = &*ctx.modules;
            let mut objects = ctx.trees.objects(call.tree);
            let mut mail = objects.meta_mail_mut(message.mail)?;
            let result = fetch(world, &mut mail, &ctx.terminal_computers(call)).await;

            objects.set_meta_mail(message.mail, mail)?;

            result
        },
    );
    routes.read::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: MetaMailRead<'static>| {
            let world = &*ctx.modules;
            let mut objects = ctx.trees.objects(call.tree);
            let mut mail = objects.meta_mail_mut(message.mail)?;
            let result = read(
                world,
                &mut mail,
                &ctx.terminal_computers(call),
                message.mail_ids.as_deref(),
            )
            .await;

            objects.set_meta_mail(message.mail, mail)?;

            result
        },
    );
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: MetaMailSend| {
            let world = &*ctx.modules;

            send(
                world,
                &ctx.trees.objects(call.tree).meta_mail(message.mail)?,
                &ctx.terminal_computers(call),
                &message.draft,
            )
            .await
        },
    );
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: MetaMailDelete<'static>| {
            let world = &*ctx.modules;
            let mut objects = ctx.trees.objects(call.tree);
            let mut mail = objects.meta_mail_mut(message.mail)?;
            let result = delete(
                world,
                &mut mail,
                &ctx.terminal_computers(call),
                message.mail_ids.as_deref(),
            )
            .await;

            objects.set_meta_mail(message.mail, mail)?;

            result
        },
    );
    routes.change::<_, _, W, greyhack_world_core::WorldError>(
        async move |ctx: &greyhack_world_router::RouteContext<'_, W>,
                    call,
                    message: MetaMailDeleteAll| {
            let world = &*ctx.modules;
            let mut objects = ctx.trees.objects(call.tree);
            let mut mail = objects.meta_mail_mut(message.mail)?;
            let result = delete_all(world, &mut mail, &ctx.terminal_computers(call)).await;

            objects.set_meta_mail(message.mail, mail)?;

            result
        },
    );
}

async fn find_connection_failure(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    mail: &MailRef,
    terminal_computers: &[ComputerId],
) -> Result<Option<MailFailure>> {
    Ok(
        match world
            .module::<greyhack_world_economy::EconomyModule>()
            .coins
            .connectivity(mail.access.computer, terminal_computers)
            .await?
        {
            Connectivity::Missing => Some(MailFailure::ComputerUnavailable),
            Connectivity::Offline => Some(MailFailure::NoInternet),
            Connectivity::Online => None,
        },
    )
}

/// Grey Hack `HelperScript.HelperMailUser.RefreshAccount`.
async fn refresh_account(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    mail: &mut MailRef,
) -> Result<Option<MailFailure>> {
    Ok(
        match world
            .module::<crate::NpcModule>()
            .mail
            .refresh_mail(&mail.address)
            .await?
        {
            Ok(inbox) => {
                mail.emails = inbox;

                None
            }
            Err(MailRefusal::Missing) => Some(MailFailure::RefreshFailed),
            Err(MailRefusal::AccountInactive) => Some(MailFailure::AccountInactive),
        },
    )
}

async fn prepare_mail(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    mail: &mut MailRef,
    terminal_computers: &[ComputerId],
) -> Result<Option<MailFailure>> {
    if let Some(failure) = find_connection_failure(world, mail, terminal_computers).await? {
        return Ok(Some(failure));
    }

    refresh_account(world, mail).await
}

fn to_protocol_email(email: &crate::Email) -> Email {
    Email {
        id: email.id.clone(),
        from: email.from.clone(),
        subject: email.subject.clone(),
        body: email.body.clone(),
        replies: email.replies.clone(),
    }
}

pub async fn fetch(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    mail: &mut MailRef,
    terminal_computers: &[ComputerId],
) -> Result<InboxContent> {
    if let Some(failure) = prepare_mail(world, mail, terminal_computers).await? {
        return Ok(InboxContent::Failure(Failure::Mail(failure)));
    }

    Ok(InboxContent::Emails(
        mail.emails.iter().map(to_protocol_email).collect(),
    ))
}

pub async fn read(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    mail: &mut MailRef,
    terminal_computers: &[ComputerId],
    mail_ids: Option<&[String]>,
) -> Result<MailReads> {
    if let Some(failure) = prepare_mail(world, mail, terminal_computers).await? {
        return Ok(MailReads::Failure(Failure::Mail(failure)));
    }

    let Some(mail_ids) = mail_ids else {
        return Ok(MailReads::Null);
    };

    Ok(MailReads::Mails(
        mail_ids
            .iter()
            .map(|id| {
                mail.emails
                    .iter()
                    .find(|candidate| candidate.id == *id)
                    .map_or(MailRead::NotFound, |candidate| {
                        MailRead::Found(to_protocol_email(candidate))
                    })
            })
            .collect(),
    ))
}

/// Grey Hack `MetaMailIntrinsics.send` does not refresh the account first.
pub async fn send(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    mail: &MailRef,
    terminal_computers: &[ComputerId],
    draft: &MailDraft,
) -> Result<Outcome> {
    if matches!(draft, MailDraft::Invalid) {
        return Ok(Outcome::Null);
    }

    if let Some(failure) = find_connection_failure(world, mail, terminal_computers).await? {
        return Ok(to_mail_failure_outcome(failure));
    }

    Ok(match draft {
        MailDraft::Invalid => Outcome::Null,
        MailDraft::Refusal(refusal) => Outcome::Failure(Failure::Refusal(refusal.clone())),
        MailDraft::Email {
            to,
            subject,
            message,
        } => match world
            .module::<crate::NpcModule>()
            .mail
            .send_mail(&mail.address, to, subject, message)
            .await?
        {
            Ok(()) => Outcome::True,
            Err(SendMailFailure::NoAccount) => to_mail_failure_outcome(MailFailure::NoAccount),
            Err(SendMailFailure::Missing) => to_mail_failure_outcome(MailFailure::WrongCredentials),
            Err(SendMailFailure::Refusal(refusal)) => {
                Outcome::Failure(Failure::Refusal(refusal.into_protocol()))
            }
            Err(SendMailFailure::AccountInactive) => {
                to_mail_failure_outcome(MailFailure::AccountInactive)
            }
            Err(SendMailFailure::Undeliverable) => {
                to_mail_failure_outcome(MailFailure::NotDelivered)
            }
            Err(SendMailFailure::RecipientInBlacklist) => {
                to_mail_failure_outcome(MailFailure::RecipientInBlacklist)
            }
            Err(SendMailFailure::BlockedPlayers) => {
                to_mail_failure_outcome(MailFailure::BlockedPlayers)
            }
            Err(SendMailFailure::BlockedNpcs) => to_mail_failure_outcome(MailFailure::BlockedNpcs),
        },
    })
}

pub async fn delete(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    mail: &mut MailRef,
    terminal_computers: &[ComputerId],
    mail_ids: Option<&[String]>,
) -> Result<Outcome> {
    if let Some(failure) = prepare_mail(world, mail, terminal_computers).await? {
        return Ok(to_mail_failure_outcome(failure));
    }

    let Some(mail_ids) = mail_ids else {
        return Ok(Outcome::Null);
    };
    let had_mail = world
        .module::<crate::NpcModule>()
        .mail
        .delete_mails(&mail.address, mail_ids)
        .await?;

    mail.emails.retain(|email| !mail_ids.contains(&email.id));

    Ok(if had_mail {
        Outcome::True
    } else {
        Outcome::Null
    })
}

pub async fn delete_all(
    world: &impl greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId>,
    mail: &mut MailRef,
    terminal_computers: &[ComputerId],
) -> Result<Outcome> {
    if let Some(failure) = prepare_mail(world, mail, terminal_computers).await? {
        return Ok(to_mail_failure_outcome(failure));
    }

    world
        .module::<crate::NpcModule>()
        .mail
        .clear_inbox(&mail.address)
        .await?;
    mail.emails.clear();

    Ok(Outcome::True)
}

const fn to_mail_failure_outcome(failure: MailFailure) -> Outcome {
    Outcome::Failure(Failure::Mail(failure))
}
