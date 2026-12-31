//! Does not reproduce Grey Hack's exact random stream.

use std::collections::HashMap;

use greyhack_behaviour::{
    FIRST_VERSION, GUEST_USER, LibraryKind, LibraryRole, ROOT_USER, Requirement, Reward, Rng, Word,
};

use crate::{Library, MemoryZone, Weakness};

const DEFAULT_METAXPLOIT_VERSION: &str = "0.0.9";

pub type VersionTable = HashMap<LibraryKind, Vec<String>>;

#[derive(Clone, Copy, Default)]
pub struct WeaknessContext<'a> {
    pub(crate) metaxploit: Option<&'a str>,
    pub(crate) table: Option<&'a VersionTable>,
}

pub(super) const PATHS: &[&str] = &[
    "/etc", "/lib", "/bin", "/usr", "/usr/bin", "/home", "/root", "/sys", "/boot",
];
pub(super) const PATH_EXISTS: &[&str] = &["/Public", "/usr", "/bin", "/lib/aptclient.so"];
pub(super) const DETAILS: &[&str] = &["loop in array", "string copy in"];
pub(super) const REQUIRED_LIBS: &[LibraryKind] = &[
    LibraryKind::KernelModule,
    LibraryKind::Init,
    LibraryKind::Net,
];

pub trait LibraryGeneration {
    #[must_use]
    fn generate(rng: &mut Rng, kind: LibraryKind, version: &str) -> Self;

    fn add_zones(&mut self, rng: &mut Rng, count: u32, hide: bool, context: WeaknessContext<'_>);

    fn add_hidden_zones(&mut self, rng: &mut Rng, context: WeaknessContext<'_>);

    fn remove_hidden_zones(&mut self);

    fn select_random_zone(&self, rng: &mut Rng, hide: bool) -> Option<usize>;

    fn renew_weakness(
        &mut self,
        rng: &mut Rng,
        zone: usize,
        index: usize,
        context: WeaknessContext<'_>,
    );

    /// Every router library has an unhidden guest shell or computer weakness with no requirements.
    fn force_router_weakness(&mut self, rng: &mut Rng, zone: usize, context: WeaknessContext<'_>);
}

impl LibraryGeneration for Library {
    fn generate(rng: &mut Rng, kind: LibraryKind, version: &str) -> Self {
        let mut library = Self {
            kind,
            version: version.to_owned(),
            zones: Vec::new(),
        };
        let router = kind.role() == LibraryRole::Router;
        let addresses = if router {
            rng.draw_in_range(1, 2)
        } else {
            rng.draw_in_range(1, 4)
        };

        let context = WeaknessContext::default();

        library.add_zones(rng, addresses, false, context);
        library.add_hidden_zones(rng, context);

        library
    }

    fn add_zones(&mut self, rng: &mut Rng, count: u32, hide: bool, context: WeaknessContext<'_>) {
        for index in 0..count {
            let zone = create_memory_zone(self, rng, hide, context);

            self.zones.push(zone);
            if self.kind.role() == LibraryRole::Router && index == count - 1 {
                self.force_router_weakness(rng, self.zones.len() - 1, context);
            }
        }
    }

    fn add_hidden_zones(&mut self, rng: &mut Rng, context: WeaknessContext<'_>) {
        if self.kind.role() == LibraryRole::Router {
            return;
        }

        let count = rng.draw_in_range(2, 4);

        self.add_zones(rng, count, true, context);
    }

    fn remove_hidden_zones(&mut self) {
        if self.kind.role() != LibraryRole::Router {
            self.zones.retain(|zone| !zone.hide);
        }
    }

    fn select_random_zone(&self, rng: &mut Rng, hide: bool) -> Option<usize> {
        let zones: Vec<usize> = (0..self.zones.len())
            .filter(|&index| self.zones[index].hide == hide)
            .collect();

        (!zones.is_empty()).then(|| zones[rng.draw_index(zones.len())])
    }

    fn renew_weakness(
        &mut self,
        rng: &mut Rng,
        zone: usize,
        index: usize,
        context: WeaknessContext<'_>,
    ) {
        let weakness = generate_weakness(
            rng,
            self.kind,
            self.zones[zone].hide,
            false,
            &self.zones[zone].weaknesses,
            context,
        );

        self.zones[zone].weaknesses[index] = weakness;
    }

    fn force_router_weakness(&mut self, rng: &mut Rng, zone: usize, context: WeaknessContext<'_>) {
        let has_router_weakness = self.zones.iter().any(|zone| {
            !zone.hide
                && zone.weaknesses.iter().any(|weakness| {
                    matches!(weakness.reward, Reward::Shell | Reward::Computer)
                        && weakness.user == GUEST_USER
                        && weakness.requirements.is_empty()
                })
        });

        if !has_router_weakness {
            let weakness = generate_weakness(
                rng,
                LibraryKind::KernelRouter,
                false,
                true,
                &self.zones[zone].weaknesses,
                context,
            );

            self.zones[zone].weaknesses.push(weakness);
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Library.AddMemZone formats a 32-bit System.Random address"
)]
fn generate_unique_address(library: &Library, rng: &mut Rng) -> String {
    loop {
        let address = format!("0x{:X}", rng.next_u64() as u32);

        if !library.zones.iter().any(|zone| zone.address == address) {
            return address;
        }
    }
}

fn create_memory_zone(
    library: &Library,
    rng: &mut Rng,
    hide: bool,
    context: WeaknessContext<'_>,
) -> MemoryZone {
    let address = generate_unique_address(library, rng);
    let count = rng.draw_in_range(2, 5);
    let mut weaknesses = Vec::new();

    for _ in 0..count {
        let weakness = generate_weakness(rng, library.kind, hide, false, &weaknesses, context);

        weaknesses.push(weakness);
    }

    MemoryZone {
        address,
        hide,
        weaknesses,
    }
}

fn select_weakness_reward(rng: &mut Rng, kind: LibraryKind, force_router: bool) -> (Reward, bool) {
    let router = kind.role() == LibraryRole::Router;
    let mut rewards = vec![Reward::Computer, Reward::Shell, Reward::RandomFolder];

    rewards.push(if router {
        Reward::FirewallDisable
    } else {
        Reward::ChangePass
    });

    match kind {
        LibraryKind::SmartAppliance => rewards.push(Reward::OverrideSettings),
        LibraryKind::TrafficNet => rewards.push(Reward::TrafficLightControl),
        _ => {}
    }

    let reward = if router && force_router {
        *rng.pick(&[Reward::Shell, Reward::Computer])
    } else {
        pick_reward(rng, &rewards)
    };

    let force_guest = force_router
        || (router
            && matches!(
                reward,
                Reward::Shell | Reward::RandomFolder | Reward::FirewallDisable
            ));

    (reward, force_guest)
}

fn generate_weakness_requirements(
    rng: &mut Rng,
    kind: LibraryKind,
    remote: bool,
    router: bool,
    force_guest: bool,
    context: WeaknessContext<'_>,
) -> (Vec<Requirement>, Option<LibraryKind>, String) {
    let mut allowed_requirements = if router {
        vec![Requirement::LocalNetwork, Requirement::ConnGateway]
    } else {
        vec![
            Requirement::Library,
            Requirement::NumberUsersRegister,
            Requirement::AnyActiveUser,
            Requirement::RootActiveUser,
            Requirement::PortForward,
            Requirement::ConnGateway,
            Requirement::GuestActiveUser,
            Requirement::PathExist,
        ]
    };

    if force_guest {
        allowed_requirements.clear();
    } else if !remote {
        allowed_requirements.retain(|requirement| {
            !matches!(
                requirement,
                Requirement::ConnGateway | Requirement::PortForward | Requirement::LocalNetwork
            )
        });
    } else if !router {
        allowed_requirements.retain(|requirement| {
            !matches!(
                requirement,
                Requirement::ConnGateway | Requirement::LocalNetwork
            )
        });
    }

    let count = if force_guest {
        0
    } else if router {
        *rng.pick(&[0u32, 1])
    } else {
        select_required_count(rng, allowed_requirements.len())
    };

    let mut requirements: Vec<Requirement> = Vec::new();
    let mut required_lib = None;
    let mut req_lib_version = String::new();

    for _ in 0..count {
        if allowed_requirements.is_empty() {
            break;
        }

        let action = rng.take(&mut allowed_requirements);

        if action == Requirement::Library {
            let libs: Vec<LibraryKind> = REQUIRED_LIBS
                .iter()
                .filter(|candidate| **candidate != kind)
                .copied()
                .collect();

            let lib = *rng.pick(&libs);

            required_lib = Some(lib);
            req_lib_version = match context.table.and_then(|table| table.get(&lib)) {
                Some(versions) if !versions.is_empty() => rng.pick(versions).clone(),
                _ => FIRST_VERSION.to_owned(),
            };
        }

        if is_requirement_compatible(&requirements, action) {
            requirements.push(action);
        }
    }

    (requirements, required_lib, req_lib_version)
}

fn generate_weakness(
    rng: &mut Rng,
    kind: LibraryKind,
    hide: bool,
    force_router: bool,
    zone: &[Weakness],
    context: WeaknessContext<'_>,
) -> Weakness {
    let router = kind.role() == LibraryRole::Router;
    let remote = kind.is_remote();
    let (reward, force_guest) = select_weakness_reward(rng, kind, force_router);
    let (requirements, required_lib, req_lib_version) =
        generate_weakness_requirements(rng, kind, remote, router, force_guest, context);
    let mut user = pick_user(rng, hide);

    if force_guest {
        GUEST_USER.clone_into(&mut user);
    }

    if user == GUEST_USER && (reward == Reward::ChangePass || !remote) {
        "normal_user".clone_into(&mut user);
    }

    let unsec_value = loop {
        let value = Word::LibraryVariable.generate(rng).to_lowercase();

        if !zone.iter().any(|weakness| weakness.unsec_value == value) {
            break value;
        }
    };

    Weakness {
        remote,
        unsec_value,
        details: (*rng.pick(DETAILS)).to_owned(),
        requirements,
        reward,
        user,
        required_lib,
        req_lib_version,
        metaxploit_version: context
            .metaxploit
            .unwrap_or(DEFAULT_METAXPLOIT_VERSION)
            .to_owned(),
        num_register_users: rng.draw_in_range(1, 2),
        num_port_forward: rng.draw_in_range(1, 3),
        num_conn_gateway: rng.draw_in_range(1, 3),
        path_exist: (*rng.pick(PATH_EXISTS)).to_owned(),
        random_path: (*rng.pick(PATHS)).to_owned(),
    }
}

pub(super) const USERS: [&str; 3] = [GUEST_USER, "normal_user", ROOT_USER];
pub(super) const USER_WEIGHTS: [u32; 3] = [70, 22, 8];

pub(super) const fn reward_weight(reward: Reward) -> u32 {
    match reward {
        Reward::Shell => 55,
        Reward::OverrideSettings => 75,
        Reward::TrafficLightControl => 50,
        _ => 45,
    }
}

fn pick_reward(rng: &mut Rng, results: &[Reward]) -> Reward {
    let weights: Vec<u32> = results.iter().copied().map(reward_weight).collect();

    results[pick_weighted_index(rng, &weights)]
}

fn pick_user(rng: &mut Rng, hide: bool) -> String {
    let weights = if hide { [60, 25, 15] } else { USER_WEIGHTS };

    USERS[pick_weighted_index(rng, &weights)].to_owned()
}

fn select_required_count(rng: &mut Rng, max: usize) -> u32 {
    let max = max.min(4);

    if max == 0 {
        return 0;
    }

    let weights: Vec<u32> = (0..max)
        .map(|i| {
            if i == 0 {
                30
            } else {
                u32::try_from(100 - max * 8).expect("the weight is nonnegative")
            }
        })
        .collect();

    u32::try_from(pick_weighted_index(rng, &weights)).expect("the weighted index fits u32")
}

pub(super) fn is_requirement_compatible(requirements: &[Requirement], action: Requirement) -> bool {
    if action != Requirement::RootActiveUser && action != Requirement::AnyActiveUser {
        return true;
    }

    !requirements.contains(&Requirement::RootActiveUser)
        && !requirements.contains(&Requirement::AnyActiveUser)
}

fn pick_weighted_index(rng: &mut Rng, weights: &[u32]) -> usize {
    let total: u32 = weights.iter().sum();

    if total == 0 {
        return 0;
    }

    let mut roll = rng.draw_in_range(0, total - 1);

    for (index, weight) in weights.iter().enumerate() {
        if roll < *weight {
            return index;
        }

        roll -= *weight;
    }

    weights.len() - 1
}

#[cfg(test)]
#[path = "tests/library.rs"]
pub(crate) mod tests;
