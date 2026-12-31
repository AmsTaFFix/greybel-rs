#[path = "support/mod.rs"]
pub(crate) mod support;

use greyhack_behaviour::{CompanyAlign, JobRole, NetworkAdmin, WorkPerformance};
use mono_random::Random;
use support::{
    create_administrator, create_colleague, create_network, create_owner, create_weak_admin,
    generate_deliveries, generate_delivery_batches,
};

use super::draw::{BREAK_SUBJECTS, SPAM_SUBJECTS, STARTER_MISSION_SUBJECT};
use super::{Administrator, Delivery, Owner, generate_mail_contents};

#[test]
fn should_mail_the_owner_about_a_poorly_or_highly_performing_colleague() {
    let network = create_network();
    let owner = create_owner(&network);
    let delivery_batches = generate_delivery_batches(&owner, &network, None);
    let work_deliveries: Vec<&Delivery> = delivery_batches
        .iter()
        .flatten()
        .filter(|delivery| delivery.subject.starts_with("about First"))
        .collect();

    assert!(!work_deliveries.is_empty());

    for delivery in work_deliveries {
        assert!(
            ["about Firstbad", "about Firstgood"].contains(&delivery.subject.as_str()),
            "{}",
            delivery.subject
        );
        assert!(delivery.text.starts_with("<WORKMAIL_"));
    }
}

#[test]
fn should_not_write_about_administrators() {
    let network = create_network();
    let owner = create_owner(&network);

    for delivery in generate_delivery_batches(&owner, &network, None)
        .iter()
        .flatten()
    {
        assert_ne!(delivery.subject, "about Firstboss");
    }
}

#[test]
fn should_deliver_work_mails_to_both_mailboxes_with_opposite_directions() {
    let network = create_network();
    let owner = create_owner(&network);

    for deliveries in generate_delivery_batches(&owner, &network, None) {
        for pair in deliveries.chunks(2) {
            let [owner_delivery, counterparty_delivery] = pair else {
                continue;
            };

            if !owner_delivery.subject.starts_with("about First") {
                continue;
            }

            assert_eq!(owner_delivery.to, owner.colleague.address);
            assert_eq!(
                counterparty_delivery.counterparty_address,
                owner_delivery.to
            );
            assert_eq!(
                owner_delivery.counterparty_address,
                counterparty_delivery.to
            );
            assert_eq!(owner_delivery.text, counterparty_delivery.text);
            assert_ne!(
                owner_delivery.is_outbound,
                counterparty_delivery.is_outbound
            );
            assert_ne!(owner_delivery.counterparty_address, owner.colleague.address);
        }
    }
}

#[test]
fn should_pick_the_work_mail_text_from_fourteen_variants() {
    let network = create_network();
    let owner = create_owner(&network);
    let mut variant_numbers = std::collections::BTreeSet::new();

    for delivery in generate_delivery_batches(&owner, &network, None)
        .iter()
        .flatten()
    {
        if let Some(number) = delivery
            .text
            .strip_prefix("<WORKMAIL_GOOD_")
            .or_else(|| delivery.text.strip_prefix("<WORKMAIL_BAD_"))
        {
            variant_numbers.insert(number.trim_end_matches('>').parse::<usize>().unwrap());
        }
    }

    assert_eq!(variant_numbers.first(), Some(&1));
    assert_eq!(variant_numbers.last(), Some(&14));
}

#[test]
fn should_skip_the_work_mail_without_a_colleague_of_the_drawn_performance() {
    let network = vec![
        create_colleague("owner", JobRole::Sales, WorkPerformance::Normal),
        create_colleague("fine", JobRole::Sales, WorkPerformance::Good),
        create_colleague("boss", JobRole::Admin, WorkPerformance::Excellent),
    ];
    let owner = create_owner(&network);

    for delivery in generate_delivery_batches(&owner, &network, None)
        .iter()
        .flatten()
    {
        assert!(!delivery.subject.starts_with("about First"));
    }
}

#[test]
fn should_send_the_break_mail_with_the_owners_break_time() {
    let network = create_network();
    let owner = create_owner(&network);
    let mails: Vec<Delivery> = generate_delivery_batches(&owner, &network, None)
        .into_iter()
        .flatten()
        .filter(|delivery| delivery.text.starts_with("<WORKMAIL_BREAK_"))
        .collect();

    assert!(!mails.is_empty());

    for pair in mails.chunks(2) {
        let [owner_delivery, counterparty_delivery] = pair else {
            panic!("a break mail goes to two mailboxes");
        };

        assert!(owner_delivery.is_outbound && !counterparty_delivery.is_outbound);
        assert!(BREAK_SUBJECTS.contains(&owner_delivery.subject.as_str()));
        assert_eq!(owner_delivery.subject, counterparty_delivery.subject);
        assert_eq!(owner_delivery.to, owner.colleague.address);
    }
}

#[test]
fn should_format_the_break_time_in_the_game_clock() {
    let network = create_network();
    let mut owner = create_owner(&network);

    owner.break_start = 24 * 3_600 + 75 * 60;

    let text = |key: &str| {
        if key.starts_with("WORKMAIL_BREAK_") {
            "at $TIME".to_owned()
        } else {
            key.to_owned()
        }
    };
    let break_delivery = (0..400).find_map(|seed| {
        generate_mail_contents(&mut Random::new(seed), &owner, &network, None, None, &text)
            .into_iter()
            .find(|delivery| delivery.text.starts_with("at "))
    });

    // `TimeSpan.Hours` of 25:15 is 1.
    assert_eq!(
        break_delivery.map(|delivery| delivery.text),
        Some("at 01:15".to_owned())
    );
}

#[test]
fn should_deliver_up_to_three_spam_mails_from_no_reply_addresses() {
    let network = create_network();
    let owner = create_owner(&network);
    let mut counts = std::collections::BTreeSet::new();

    for deliveries in generate_delivery_batches(&owner, &network, None) {
        let spam: Vec<&Delivery> = deliveries
            .iter()
            .filter(|delivery| delivery.counterparty_address.starts_with("no-reply@"))
            .collect();

        counts.insert(spam.len());

        for delivery in spam {
            assert!(SPAM_SUBJECTS.contains(&delivery.subject.as_str()));
            assert!(
                std::path::Path::new(&delivery.counterparty_address)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("com"))
            );
            assert!(delivery.text.starts_with("<WORKMAIL_SPAM_"));
            assert_eq!(delivery.to, owner.colleague.address);
            assert!(!delivery.is_outbound);
        }
    }

    assert_eq!(counts.into_iter().collect::<Vec<_>>(), [0, 1, 2, 3]);
}

#[test]
fn should_only_write_zero_day_mails_for_aligned_owners() {
    let network = create_network();
    let unaligned_owner = create_owner(&network);
    let aligned_owner = Owner {
        company_align: CompanyAlign::Bad,
        day_zero_contact: Some("good@corp.com".to_owned()),
        ..create_owner(&network)
    };

    for deliveries in generate_delivery_batches(&unaligned_owner, &network, None) {
        assert!(
            deliveries
                .iter()
                .all(|delivery| delivery.subject != "About the company")
        );
    }

    for deliveries in generate_delivery_batches(&aligned_owner, &network, None) {
        let owner_delivery = deliveries
            .iter()
            .find(|delivery| {
                delivery.subject == "About the company"
                    && delivery.to == aligned_owner.colleague.address
            })
            .expect("an aligned NPC always receives the zero-day mail");
        let contact = deliveries
            .iter()
            .find(|delivery| {
                delivery.subject == "About the company" && delivery.to == "good@corp.com"
            })
            .expect("the contact receives it too");

        assert!(owner_delivery.text.starts_with("<WORKMAIL_0D_BAD_"));
        assert_eq!(owner_delivery.text, contact.text);
        assert_eq!(owner_delivery.counterparty_address, "good@corp.com");
        assert!(owner_delivery.is_outbound && !contact.is_outbound);
        // The zero-day mail is the last the game puts into the mailbox.
        assert_eq!(
            deliveries.last().map(|delivery| delivery.to.as_str()),
            Some("good@corp.com")
        );
    }
}

#[test]
fn should_write_about_the_administrator_by_the_administrators_performance() {
    let network = create_network();
    let owner = create_owner(&network);
    let poor_administrator = create_administrator(create_weak_admin());
    let good_administrator = create_administrator(NetworkAdmin {
        work_performance: WorkPerformance::VeryGood,
        ..create_weak_admin()
    });
    let normal_administrator = create_administrator(NetworkAdmin {
        work_performance: WorkPerformance::Normal,
        ..create_weak_admin()
    });
    let super_admin = create_administrator(NetworkAdmin {
        intelligence: 9,
        pc_experience: 9,
        work_performance: WorkPerformance::Good,
        dead_or_fired: true,
    });
    let collect_admin_mail_prefixes =
        |admin: &Administrator| -> std::collections::BTreeSet<String> {
            generate_delivery_batches(&owner, &network, Some(admin))
                .into_iter()
                .flatten()
                .filter(|delivery| delivery.subject == "about the admin")
                .map(|delivery| delivery.text.rsplit_once('_').unwrap().0.to_owned())
                .collect()
        };

    assert_eq!(
        collect_admin_mail_prefixes(&poor_administrator),
        ["<WORKMAIL_ADMIN_BAD".to_owned()].into()
    );
    assert_eq!(
        collect_admin_mail_prefixes(&good_administrator),
        ["<WORKMAIL_ADMIN_GOOD".to_owned()].into()
    );
    assert!(collect_admin_mail_prefixes(&normal_administrator).is_empty());
    // A dead or fired administrator still counts as super (`IsSuperAdmin` without `checkDeadOrFired`).
    assert_eq!(
        collect_admin_mail_prefixes(&super_admin),
        ["<WORKMAIL_ADMIN_SUPER".to_owned()].into()
    );
}

#[test]
fn should_not_write_about_the_administrator_to_the_administrator() {
    let network = create_network();
    let admin_owner = Owner {
        colleague: network[3].clone(),
        ..create_owner(&network)
    };

    for delivery in generate_delivery_batches(
        &admin_owner,
        &network,
        Some(&create_administrator(create_weak_admin())),
    )
    .iter()
    .flatten()
    {
        assert_ne!(delivery.subject, "about the admin");
    }
}

#[test]
fn should_draw_the_same_mails_for_the_same_seed() {
    let network = create_network();
    let owner = create_owner(&network);

    assert_eq!(
        generate_deliveries(7, &owner, &network, None),
        generate_deliveries(7, &owner, &network, None)
    );
}

#[test]
fn should_write_about_the_mission_contact_in_most_mission_networks() {
    let network = create_network();
    let owner = create_owner(&network);
    let mut mission_network_count = 0;

    for seed in 0..200 {
        let mails: Vec<Delivery> = generate_mail_contents(
            &mut Random::new(seed),
            &owner,
            &network,
            None,
            Some("10.0.0.7"),
            &support::resolve_text,
        )
        .into_iter()
        .filter(|delivery| delivery.subject == STARTER_MISSION_SUBJECT)
        .collect();

        if mails.is_empty() {
            continue;
        }

        mission_network_count += 1;

        let [owner_delivery, counterparty_delivery] = mails.as_slice() else {
            panic!("a starter mission mail goes to two mailboxes");
        };

        assert_eq!(owner_delivery.to, owner.colleague.address);
        assert_eq!(
            owner_delivery.is_outbound,
            !counterparty_delivery.is_outbound
        );
        assert!(owner_delivery.text.starts_with("<WORKMAIL_MISSIONS_"));
        assert_eq!(owner_delivery.text, counterparty_delivery.text);
    }

    // `random.Next(5) > 0`: four of five.
    assert!(
        (140..=180).contains(&mission_network_count),
        "{mission_network_count} of 200"
    );
}

#[test]
fn should_not_write_about_a_mission_without_one() {
    let network = create_network();
    let owner = create_owner(&network);

    for deliveries in generate_delivery_batches(&owner, &network, None) {
        assert!(
            deliveries
                .iter()
                .all(|delivery| delivery.subject != STARTER_MISSION_SUBJECT)
        );
    }
}

#[test]
fn should_have_the_seven_starter_mission_texts_with_the_contact() {
    let texts = greyhack_world_assets::GameTextTable::english();

    for number in 1..=7 {
        let text = texts
            .get(&format!("WORKMAIL_MISSIONS_{number}"))
            .unwrap_or_else(|| panic!("WORKMAIL_MISSIONS_{number}"));

        assert!(
            text.contains("$LOCAL_IP"),
            "WORKMAIL_MISSIONS_{number}: {text}"
        );
    }
}
