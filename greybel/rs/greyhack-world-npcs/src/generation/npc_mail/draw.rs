//! Grey Hack `Persona.GenerateMailsContents`.

use greyhack_behaviour::{CompanyAlign, JobRole, SECONDS_PER_HOUR, Word, WorkPerformance};
use mono_random::Random;

use super::{Administrator, Colleague, Delivery, Owner};

pub(super) const BREAK_SUBJECTS: [&str; 3] = [
    "coffee during the break?",
    "I have a break later",
    "I will be in the break room",
];
pub(super) const STARTER_MISSION_SUBJECT: &str = "something suspicious";
pub(super) const SPAM_SUBJECTS: [&str; 3] = [
    "Don't miss this opportunity!",
    "a discount for you!",
    "You can't miss these offers!",
];

/// Deliveries follow the game's mailbox order; `network` is in `NetworkLan.GetNpcInfos` order.
/// The game throws where it indexes an empty list (no other NPC, no administrator); those steps
/// produce nothing here.
pub(crate) fn generate_mail_contents(
    random: &mut Random,
    owner: &Owner,
    network: &[Colleague],
    administrator: Option<&Administrator>,
    mission_contact: Option<&str>,
    text: &dyn Fn(&str) -> String,
) -> Vec<Delivery> {
    let mut deliveries = Vec::new();
    let mut available_colleagues: Vec<&Colleague> = network.iter().collect();

    generate_mail_work_performance(
        random,
        owner,
        network,
        &mut available_colleagues,
        administrator,
        text,
        &mut deliveries,
    );
    if let Some(contact) = mission_contact {
        generate_mail_starter_mission(
            random,
            owner,
            &available_colleagues,
            contact,
            text,
            &mut deliveries,
        );
    }

    generate_mail_schedule(random, owner, &available_colleagues, text, &mut deliveries);
    generate_mail_spam(random, owner, text, &mut deliveries);

    if owner.company_align != CompanyAlign::None {
        generate_mail_zero_day(random, owner, text, &mut deliveries);
    }

    deliveries
}

/// Grey Hack `Persona.GenerateMailWorkPerformance`.
fn generate_mail_work_performance(
    random: &mut Random,
    owner: &Owner,
    network: &[Colleague],
    available_colleagues: &mut Vec<&Colleague>,
    administrator: Option<&Administrator>,
    text: &dyn Fn(&str) -> String,
    deliveries: &mut Vec<Delivery>,
) {
    let mut poor_performer_names = Vec::new();
    let mut good_performer_names = Vec::new();

    for colleague in network {
        if colleague.job_role == JobRole::Admin {
            continue;
        }

        if colleague.work_performance > WorkPerformance::Good {
            good_performer_names.push(colleague.first_name.clone());
        } else if colleague.work_performance == WorkPerformance::VeryPoor {
            poor_performer_names.push(colleague.first_name.clone());
        }
    }

    let is_outbound = random.next_below(2) == 1;
    let is_good = random.next_below(2) == 1;
    let performer_names = if is_good {
        &mut good_performer_names
    } else {
        &mut poor_performer_names
    };

    if performer_names.is_empty() {
        return;
    }

    available_colleagues.retain(|colleague| colleague.surname != owner.colleague.surname);
    remove_first(performer_names, &owner.colleague.surname);

    let Some(counterparty) = select_random(random, available_colleagues) else {
        return;
    };

    remove_first(performer_names, &counterparty.surname);

    let key = if is_good { "GOOD" } else { "BAD" };
    let number = 1 + random.next_below(14);
    let message = text(&format!("WORKMAIL_{key}_{number}"));

    if performer_names.is_empty() {
        return;
    }

    let subject_npc_name = performer_names[random.next_below(performer_names.len())].clone();
    let message = message.replace("$NPC", &subject_npc_name);
    let subject = format!("about {subject_npc_name}");

    deliveries.push(Delivery {
        to: owner.colleague.address.clone(),
        counterparty_address: counterparty.address.clone(),
        subject: subject.clone(),
        text: message.clone(),
        is_outbound,
    });
    deliveries.push(Delivery {
        to: counterparty.address.clone(),
        counterparty_address: owner.colleague.address.clone(),
        subject,
        text: message,
        is_outbound: !is_outbound,
    });

    if owner.colleague.job_role != JobRole::Admin
        && let Some(administrator) = administrator
    {
        generate_mail_admin_performance(
            random,
            owner,
            &counterparty.address,
            administrator,
            text,
            deliveries,
        );
    }
}

/// Grey Hack `Persona.GenerateMailAdminPerformance`.
fn generate_mail_admin_performance(
    random: &mut Random,
    owner: &Owner,
    counterparty_address: &str,
    administrator: &Administrator,
    text: &dyn Fn(&str) -> String,
    deliveries: &mut Vec<Delivery>,
) {
    if random.next_below(3) == 0 {
        return;
    }

    let stats = &administrator.stats;
    let (key, variants) = if stats.is_super_admin_by_stats() {
        ("SUPER", 4)
    } else if stats.work_performance > WorkPerformance::Good {
        ("GOOD", 7)
    } else if stats.work_performance == WorkPerformance::VeryPoor {
        ("BAD", 7)
    } else {
        return;
    };
    let is_outbound = random.next_below(2) == 1;
    let number = 1 + random.next_below(variants);
    let message =
        text(&format!("WORKMAIL_ADMIN_{key}_{number}")).replace("$NPC", &administrator.surname);
    let subject = "about the admin";

    deliveries.push(Delivery {
        to: owner.colleague.address.clone(),
        counterparty_address: counterparty_address.to_owned(),
        subject: subject.to_owned(),
        text: message.clone(),
        is_outbound,
    });
    deliveries.push(Delivery {
        to: counterparty_address.to_owned(),
        counterparty_address: owner.colleague.address.clone(),
        subject: subject.to_owned(),
        text: message,
        is_outbound: !is_outbound,
    });
}

/// Grey Hack `Persona.GenerateMailStarterMission`.
fn generate_mail_starter_mission(
    random: &mut Random,
    owner: &Owner,
    available_colleagues: &[&Colleague],
    contact: &str,
    text: &dyn Fn(&str) -> String,
    deliveries: &mut Vec<Delivery>,
) {
    if random.next_below(5) == 0 {
        return;
    }

    let Some(counterparty) = select_random(random, available_colleagues) else {
        return;
    };
    let is_outbound = random.next_below(2) == 1;
    let number = 1 + random.next_below(7);
    let message = text(&format!("WORKMAIL_MISSIONS_{number}")).replace("$LOCAL_IP", contact);

    deliveries.push(Delivery {
        to: owner.colleague.address.clone(),
        counterparty_address: counterparty.address.clone(),
        subject: STARTER_MISSION_SUBJECT.to_owned(),
        text: message.clone(),
        is_outbound,
    });
    deliveries.push(Delivery {
        to: counterparty.address.clone(),
        counterparty_address: owner.colleague.address.clone(),
        subject: STARTER_MISSION_SUBJECT.to_owned(),
        text: message,
        is_outbound: !is_outbound,
    });
}

/// Grey Hack `Persona.GenerateMailSchedule`.
fn generate_mail_schedule(
    random: &mut Random,
    owner: &Owner,
    available_colleagues: &[&Colleague],
    text: &dyn Fn(&str) -> String,
    deliveries: &mut Vec<Delivery>,
) {
    if random.next_below(5) < 3 {
        return;
    }

    let Some(counterparty) = select_random(random, available_colleagues) else {
        return;
    };
    let subject = BREAK_SUBJECTS[random.next_below(BREAK_SUBJECTS.len())];
    let number = 1 + random.next_below(5);
    let message = text(&format!("WORKMAIL_BREAK_{number}")).replace(
        "$TIME",
        &format!(
            "{:02}:{:02}",
            owner.break_start / SECONDS_PER_HOUR % 24,
            owner.break_start / 60 % 60
        ),
    );

    deliveries.push(Delivery {
        to: owner.colleague.address.clone(),
        counterparty_address: counterparty.address.clone(),
        subject: subject.to_owned(),
        text: message.clone(),
        is_outbound: true,
    });
    deliveries.push(Delivery {
        to: counterparty.address.clone(),
        counterparty_address: owner.colleague.address.clone(),
        subject: subject.to_owned(),
        text: message,
        is_outbound: false,
    });
}

/// `Persona.GenerateMailSpam`.
fn generate_mail_spam(
    random: &mut Random,
    owner: &Owner,
    text: &dyn Fn(&str) -> String,
    deliveries: &mut Vec<Delivery>,
) {
    for _ in 0..random.next_below(4) {
        let subject = SPAM_SUBJECTS[random.next_below(SPAM_SUBJECTS.len())];
        let number = 1 + random.next_below(5);
        let message = text(&format!("WORKMAIL_SPAM_{number}"));
        let company = Word::Corporation.generate_with_index(|length| random.next_below(length));

        deliveries.push(Delivery {
            to: owner.colleague.address.clone(),
            counterparty_address: format!("no-reply@{company}.com"),
            subject: subject.to_owned(),
            text: message,
            is_outbound: false,
        });
    }
}

/// `Persona.GenerateMailZeroDay`.
fn generate_mail_zero_day(
    random: &mut Random,
    owner: &Owner,
    text: &dyn Fn(&str) -> String,
    deliveries: &mut Vec<Delivery>,
) {
    let number = 1 + random.next_below(5);
    let message = text(&format!(
        "WORKMAIL_0D_{}_{number}",
        owner.company_align.game_name()
    ));
    let Some(contact) = &owner.day_zero_contact else {
        return;
    };

    deliveries.push(Delivery {
        to: owner.colleague.address.clone(),
        counterparty_address: contact.clone(),
        subject: "About the company".to_owned(),
        text: message.clone(),
        is_outbound: true,
    });
    deliveries.push(Delivery {
        to: contact.clone(),
        counterparty_address: owner.colleague.address.clone(),
        subject: "About the company".to_owned(),
        text: message,
        is_outbound: false,
    });
}

/// `Random.Next(items.Count)`.
fn select_random<T: Copy>(random: &mut Random, items: &[T]) -> Option<T> {
    (!items.is_empty()).then(|| items[random.next_below(items.len())])
}

/// `List<string>.Remove`: removes the first equal entry.
fn remove_first(names: &mut Vec<String>, name: &str) {
    if let Some(index) = names.iter().position(|candidate| candidate == name) {
        names.remove(index);
    }
}
