use greyhack_behaviour::{
    FIRST_VERSION, GUEST_USER, LibraryKind, ROOT_USER, Requirement, Reward, Word, path,
};
use mono_random::Random;

use super::library::{
    DETAILS, PATH_EXISTS, PATHS, REQUIRED_LIBS, USER_WEIGHTS, USERS, is_requirement_compatible,
    reward_weight,
};
use crate::{DebugLibraryState, Weakness, ZeroDay, ZeroDayObject, ZeroDayObjectKind};

impl DebugLibraryState {
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Library.GenerateZeroDayVulnerability initializes System.Random with a C# int seed"
    )]
    pub fn generate_zero_day(&self) -> ZeroDay {
        let mut random = Random::new(self.seed as i32);
        let address = format!("0x{:X}", random.next_int());

        ZeroDay {
            address,
            objects: generate_objects(self.seed),
            vulnerability: generate_vulnerability(&self.path, &mut random),
        }
    }
}

const ROOT_METHODS: &[&str] = &[
    "create_folder",
    "create_group",
    "delete_group",
    "create_user",
    "delete_user",
];

fn select_random_subset(random: &mut Random, original: &[&str]) -> Vec<String> {
    let mut pool = original.to_vec();
    let count = random.next_below(pool.len()) + 1;

    (0..count)
        .map(|_| pool.remove(random.next_below(pool.len())).to_owned())
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Library.GenerateZeroDayVulnerability initializes System.Random with a C# int seed"
)]
fn generate_objects(seed: i64) -> Vec<ZeroDayObject> {
    let mut random = Random::new(seed as i32);

    [
        (
            ZeroDayObjectKind::Computer,
            &[
                "create_folder",
                "touch",
                "create_user",
                "delete_user",
                "create_group",
                "delete_group",
            ][..],
        ),
        (
            ZeroDayObjectKind::File,
            &[
                "move",
                "rename",
                "delete",
                "set_group",
                "set_owner",
                "chmod",
            ][..],
        ),
    ]
    .into_iter()
    .map(|(kind, methods)| {
        let methods = select_random_subset(&mut random, methods);
        let access = if methods
            .iter()
            .any(|method| ROOT_METHODS.contains(&method.as_str()))
        {
            ROOT_USER
        } else {
            USERS[random.next_below(USERS.len())]
        };

        ZeroDayObject {
            kind,
            methods,
            access: access.to_owned(),
        }
    })
    .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Library.GenerateZeroDayVulnerability converts the random draw to a C# float"
)]
fn pick_by_weight(random: &mut Random, weights: &[f32]) -> usize {
    let total: f32 = weights.iter().sum();
    let mut value = random.next_double() as f32 * total;

    for (index, weight) in weights.iter().enumerate() {
        value -= weight;
        if value < 0.0 {
            return index;
        }
    }

    weights.len().saturating_sub(1)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "Library.GenerateZeroDayVulnerability computes requirement weights with C# floats"
)]
fn select_zero_day_reward(kind: Option<LibraryKind>, router: bool, random: &mut Random) -> Reward {
    let mut results = if router {
        vec![
            Reward::Computer,
            Reward::Shell,
            Reward::RandomFolder,
            Reward::FirewallDisable,
        ]
    } else {
        vec![
            Reward::Computer,
            Reward::Shell,
            Reward::RandomFolder,
            Reward::ChangePass,
        ]
    };

    match kind {
        Some(LibraryKind::SmartAppliance) => results.push(Reward::OverrideSettings),
        Some(LibraryKind::TrafficNet) => results.push(Reward::TrafficLightControl),
        _ => {}
    }

    let weights = results
        .iter()
        .map(|reward| reward_weight(*reward) as f32)
        .collect::<Vec<f32>>();

    results[pick_by_weight(random, &weights)]
}

fn generate_zero_day_requirements(
    random: &mut Random,
    router: bool,
    remote: bool,
    no_requirements: bool,
) -> (Vec<Requirement>, Option<LibraryKind>) {
    let mut candidates = if router {
        vec![Requirement::LocalNetwork, Requirement::ConnGateway]
    } else {
        vec![
            Requirement::Library,
            Requirement::NumberUsersRegister,
            Requirement::AnyActiveUser,
            Requirement::RootActiveUser,
            Requirement::LocalNetwork,
            Requirement::PortForward,
            Requirement::ConnGateway,
            Requirement::GuestActiveUser,
            Requirement::PathExist,
        ]
    };

    if no_requirements {
        candidates.clear();
    } else {
        candidates.retain(|requirement| {
            !matches!(
                requirement,
                Requirement::RootActiveUser
                    | Requirement::AnyActiveUser
                    | Requirement::GuestActiveUser
                    | Requirement::PortForward
            )
        });

        if !remote {
            candidates.retain(|requirement| {
                !matches!(
                    requirement,
                    Requirement::ConnGateway | Requirement::PortForward | Requirement::LocalNetwork
                )
            });
        } else if !router {
            candidates.retain(|requirement| {
                !matches!(
                    requirement,
                    Requirement::ConnGateway | Requirement::LocalNetwork
                )
            });
        }
    }

    let mut requirements = Vec::new();

    let mut required_lib = None;

    while !candidates.is_empty() {
        let index = pick_by_weight(random, &vec![50.0; candidates.len()]);
        let requirement = candidates.remove(index);

        if requirement == Requirement::Library {
            required_lib = Some(REQUIRED_LIBS[random.next_below(REQUIRED_LIBS.len())]);
        }

        if is_requirement_compatible(&requirements, requirement) {
            requirements.push(requirement);
        }
    }

    (requirements, required_lib)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "Library.GenerateZeroDayVulnerability computes user weights with C# floats"
)]
fn generate_vulnerability(path: &str, random: &mut Random) -> Weakness {
    let kind = LibraryKind::from_file_name(path::file_name(path));
    let router = kind == Some(LibraryKind::KernelRouter);
    let remote = kind.is_some_and(LibraryKind::is_remote);
    let reward = select_zero_day_reward(kind, router, random);
    let no_requirements = router
        && matches!(
            reward,
            Reward::Shell | Reward::RandomFolder | Reward::FirewallDisable
        );

    let (requirements, required_lib) =
        generate_zero_day_requirements(random, router, remote, no_requirements);
    let req_lib_version = FIRST_VERSION.to_owned();
    let unsec_value = Word::LibraryVariable
        .generate_with_index(|length| random.next_below(length))
        .to_lowercase();

    // The weakness is always guest regardless of the drawn user.
    pick_by_weight(random, &USER_WEIGHTS.map(|weight| weight as f32));

    let num_register_users =
        u32::try_from(random.next_below(2)).expect("the draw is below two") + 1;
    let num_port_forward =
        u32::try_from(random.next_below(3)).expect("the draw is below three") + 1;
    let num_conn_gateway =
        u32::try_from(random.next_below(3)).expect("the draw is below three") + 1;
    let path_exist = PATH_EXISTS[random.next_below(PATH_EXISTS.len())].to_owned();
    let random_path = PATHS[random.next_below(PATHS.len())].to_owned();
    let details = DETAILS[random.next_below(DETAILS.len())].to_owned();

    Weakness {
        remote,
        unsec_value,
        details,
        requirements,
        reward,
        user: GUEST_USER.to_owned(),
        required_lib,
        req_lib_version,
        metaxploit_version: "0.0.0".to_owned(),
        num_register_users,
        num_port_forward,
        num_conn_gateway,
        path_exist,
        random_path,
    }
}
