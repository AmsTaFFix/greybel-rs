use greyhack_behaviour::{CompanyAlign, JobRole, NetworkAdmin, WorkPerformance};
use mono_random::Random;

use super::super::{Administrator, Colleague, Delivery, Owner, generate_mail_contents};

pub(super) fn create_colleague(
    surname: &str,
    role: JobRole,
    performance: WorkPerformance,
) -> Colleague {
    Colleague {
        surname: surname.to_owned(),
        first_name: format!("First{surname}"),
        address: format!("{surname}@corp.com"),
        job_role: role,
        work_performance: performance,
    }
}

pub(super) fn create_network() -> Vec<Colleague> {
    vec![
        create_colleague("owner", JobRole::Sales, WorkPerformance::Normal),
        create_colleague("bad", JobRole::Sales, WorkPerformance::VeryPoor),
        create_colleague("good", JobRole::Sales, WorkPerformance::Excellent),
        create_colleague("boss", JobRole::Admin, WorkPerformance::VeryPoor),
    ]
}

pub(super) fn create_owner(network: &[Colleague]) -> Owner {
    Owner {
        colleague: network[0].clone(),
        break_start: 11 * 3_600 + 45 * 60,
        company_align: CompanyAlign::None,
        day_zero_contact: None,
    }
}

pub(super) fn create_administrator(stats: NetworkAdmin) -> Administrator {
    Administrator {
        surname: "boss".to_owned(),
        stats,
    }
}

pub(super) fn create_weak_admin() -> NetworkAdmin {
    NetworkAdmin {
        intelligence: 2,
        pc_experience: 2,
        work_performance: WorkPerformance::VeryPoor,
        dead_or_fired: false,
    }
}

pub(super) fn resolve_text(key: &str) -> String {
    format!("<{key}>")
}

pub(super) fn generate_deliveries(
    seed: i32,
    owner: &Owner,
    network: &[Colleague],
    admin: Option<&Administrator>,
) -> Vec<Delivery> {
    generate_mail_contents(
        &mut Random::new(seed),
        owner,
        network,
        admin,
        None,
        &resolve_text,
    )
}

pub(super) fn generate_delivery_batches(
    owner: &Owner,
    network: &[Colleague],
    admin: Option<&Administrator>,
) -> Vec<Vec<Delivery>> {
    (0..400)
        .map(|seed| generate_deliveries(seed, owner, network, admin))
        .collect()
}
