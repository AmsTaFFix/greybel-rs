use crate::{JobRole, Rng, WorldSeed, generate_license_plate};

pub fn assign_role(roles: &mut Vec<JobRole>, rng: &mut Rng) -> JobRole {
    if roles.is_empty() {
        return JobRole::Sales;
    }

    let role = roles[rng.draw_index(roles.len())];

    if role == JobRole::ProjectManager {
        roles.retain(|other| *other != JobRole::ProjectManager);
    }

    role
}

pub fn draw_plate(seed: &WorldSeed, rng: &mut Rng, public_ip: &str, user: &str) -> Option<String> {
    (rng.draw_in_range(0, 1) == 1)
        .then(|| generate_license_plate(seed, public_ip, user))
        .flatten()
}
