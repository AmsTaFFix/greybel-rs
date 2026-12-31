use greyhack_world_core::Login;
use greyhack_world_npcs::{Email, SendMailFailure};

use crate::support::npc_mail::{PASSWORD, create_network_world, inbox, inboxes};

#[tokio::test]
async fn should_reject_sending_after_the_account_is_deleted() {
    let (world, _, members) = create_network_world().await;
    let address = "stale@example.com";

    world
        .modules
        .npcs
        .mail
        .add_mail_account(address, PASSWORD)
        .await
        .unwrap();
    world
        .modules
        .npcs
        .mail
        .delete_mail_account(address)
        .await
        .unwrap();

    assert!(matches!(
        world
            .modules
            .npcs
            .mail
            .send_mail(address, &members[0].address, "subject", "body")
            .await,
        Ok(Err(SendMailFailure::Missing))
    ));
}

#[tokio::test]
async fn should_generate_the_mails_of_an_npc_account_on_its_first_login_only() {
    let (world, _, members) = create_network_world().await;

    for member in &members {
        assert!(inbox(&world, &member.address).await.is_empty());
    }

    for member in &members {
        assert_eq!(
            world
                .modules
                .npcs
                .mail
                .authenticate_mail_account(&member.address, PASSWORD)
                .await
                .unwrap(),
            Login::Valid
        );
    }

    let inboxes_after_first_login = inboxes(&world, &members).await;

    assert!(
        inboxes_after_first_login
            .iter()
            .any(|inbox| !inbox.is_empty())
    );

    for member in &members {
        world
            .modules
            .npcs
            .mail
            .authenticate_mail_account(&member.address, PASSWORD)
            .await
            .unwrap();
    }

    assert_eq!(inboxes(&world, &members).await, inboxes_after_first_login);
}

#[tokio::test]
async fn should_mail_the_colleagues_the_npc_writes_to() {
    let (world, _, members) = create_network_world().await;
    let addresses: Vec<&str> = members
        .iter()
        .map(|member| member.address.as_str())
        .collect();

    for member in &members {
        world
            .modules
            .npcs
            .mail
            .authenticate_mail_account(&member.address, PASSWORD)
            .await
            .unwrap();
    }

    for (member, inbox) in members.iter().zip(inboxes(&world, &members).await) {
        for email in &inbox {
            if email.from.starts_with("no-reply@") {
                continue;
            }

            let sender_address = &email.from;

            assert!(
                addresses.contains(&sender_address.as_str()),
                "{sender_address}"
            );

            let counterpart_inbox = self::inbox(&world, sender_address).await;
            let is_reply = email.body.starts_with("> ");

            assert!(
                counterpart_inbox
                    .iter()
                    .any(|mail| mail.from == member.address
                        && mail.subject == email.subject
                        && mail.body.trim_start_matches("> ")
                            == email.body.trim_start_matches("> ")
                        && mail.body.starts_with("> ") != is_reply),
                "{sender_address} has no counterpart of {email:?}"
            );
        }
    }
}

#[tokio::test]
async fn should_refuse_wrong_passwords_without_generating() {
    let (world, _, members) = create_network_world().await;

    for member in &members {
        assert_eq!(
            world
                .modules
                .npcs
                .mail
                .authenticate_mail_account(&member.address, "wrong")
                .await
                .unwrap(),
            Login::InvalidCredentials
        );
    }

    for inbox in inboxes(&world, &members).await {
        assert!(inbox.is_empty());
    }
}

#[tokio::test]
async fn should_not_generate_for_a_fired_npc_account() {
    let (world, public_ip, members) = create_network_world().await;
    let fired_member = &members[0];
    let user = world
        .modules
        .npcs
        .npcs
        .npc(fired_member.person)
        .await
        .unwrap()
        .map(|npc| npc.user)
        .unwrap();

    world
        .modules
        .npcs
        .jobs
        .fire_npc(&public_ip, &user)
        .await
        .unwrap();

    assert_eq!(
        world
            .modules
            .npcs
            .mail
            .authenticate_mail_account(&fired_member.address, PASSWORD)
            .await
            .unwrap(),
        Login::AccountInactive
    );
    assert!(inbox(&world, &fired_member.address).await.is_empty());
}

#[tokio::test]
async fn should_generate_an_npc_account_before_a_mail_is_delivered_to_it() {
    let (world, _, members) = create_network_world().await;
    let mut has_generated_account = false;

    for member in &members {
        world
            .modules
            .npcs
            .mail
            .deliver_mail(
                &member.address,
                "player@home.com",
                "Hello",
                "From the player",
            )
            .await
            .unwrap()
            .unwrap();

        // The delivered mail is the newest, so it follows the generated mails.
        let inbox = inbox(&world, &member.address).await;

        assert_eq!(inbox[0].subject, "Hello");
        assert_eq!(inbox[0].from, "player@home.com");
        has_generated_account |= inbox.len() > 1;
    }

    assert!(has_generated_account);

    let delivered_inboxes = inboxes(&world, &members).await;

    for member in &members {
        world
            .modules
            .npcs
            .mail
            .authenticate_mail_account(&member.address, PASSWORD)
            .await
            .unwrap();
    }

    assert_eq!(inboxes(&world, &members).await, delivered_inboxes);
}

#[tokio::test]
async fn should_not_generate_for_accounts_without_an_npc() {
    let (world, _, _) = create_network_world().await;

    world
        .modules
        .npcs
        .mail
        .add_mail_account("player@home.com", PASSWORD)
        .await
        .unwrap();

    assert_eq!(
        world
            .modules
            .npcs
            .mail
            .authenticate_mail_account("player@home.com", PASSWORD)
            .await
            .unwrap(),
        Login::Valid
    );
    assert!(inbox(&world, "player@home.com").await.is_empty());
}

#[tokio::test]
async fn should_list_the_newest_mail_first() {
    let (world, _, _) = create_network_world().await;

    world
        .modules
        .npcs
        .mail
        .add_mail_account("player@home.com", PASSWORD)
        .await
        .unwrap();

    for subject in ["First", "Second", "Third"] {
        world
            .modules
            .npcs
            .mail
            .deliver_mail("player@home.com", "other@home.com", subject, "text")
            .await
            .unwrap();
    }

    let subjects: Vec<String> = inbox(&world, "player@home.com")
        .await
        .into_iter()
        .map(|email| email.subject)
        .collect();

    assert_eq!(subjects, ["Third", "Second", "First"]);
}

#[tokio::test]
async fn should_keep_the_generation_state_of_a_restored_account() {
    let (world, _, members) = create_network_world().await;
    let address = &members[1].address;
    let mail = Email {
        id: String::new(),
        from: "a@b.com".to_owned(),
        subject: "Thread".to_owned(),
        body: "first".to_owned(),
        replies: vec!["> second".to_owned()],
    };

    world
        .modules
        .npcs
        .mail
        .restore_mail_account(address, PASSWORD, true, std::slice::from_ref(&mail))
        .await
        .unwrap();
    world
        .modules
        .npcs
        .mail
        .authenticate_mail_account(address, PASSWORD)
        .await
        .unwrap();

    let stored_inbox = inbox(&world, address).await;

    assert_eq!(stored_inbox.len(), 1);
    assert_eq!(stored_inbox[0].replies, mail.replies);
    assert_eq!(stored_inbox[0].body, mail.body);
}
