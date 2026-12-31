use greyhack_behaviour::{
    COMPUTER_SERVICES, DeviceKind, FIRST_VERSION, FileKind, KERNEL_ROUTER_PATH, LIBRARY_FOLDER,
    LibraryKind, PermissionSet, ROOT_USER, ROUTER_PORT, Rng, ServiceId, SmartApplianceSettings,
    Word, iterate_lan_hosts, to_library_path,
};
use greyhack_world_core::model::{STANDARD_DISK_MB, STANDARD_RAM_MB};
use greyhack_world_core::{Hardware, NetCard, Part, Port, User};
use greyhack_world_libraries::{ComputerDraft, Library, LibraryGeneration as _};

use super::filesystem::{add_libraries, build_filesystem};
use super::{ComputerOptions, create_system_processes, generate_library_version};

pub(crate) const ROUTER_NAME: &str = "router";

const MAX_SERVICES: u32 = 3;
const MIN_GENERATED_USERS: u32 = 1;
const MAX_GENERATED_USERS: u32 = 3;
const NETWORK_CARD: &str = "Realtek RTL8111";

pub(crate) fn resolve_lan_address(
    rng: &mut Rng,
    router_ip: &str,
    used_addresses: &[String],
    choice: Option<&String>,
) -> Option<String> {
    match choice {
        Some(address)
            if used_addresses.contains(address)
                || *address == router_ip
                || !iterate_lan_hosts(router_ip).any(|host| host == *address) =>
        {
            None
        }
        Some(address) => Some(address.clone()),
        None => {
            let unused_addresses = iterate_lan_hosts(router_ip)
                .filter(|address| !used_addresses.contains(address))
                .collect::<Vec<_>>();

            (!unused_addresses.is_empty()).then(|| rng.pick(&unused_addresses).clone())
        }
    }
}

fn generate_computer_users(
    rng: &mut Rng,
    options: &ComputerOptions,
    device_kind: DeviceKind,
) -> Vec<(String, String)> {
    options.users.clone().unwrap_or_else(|| match device_kind {
        DeviceKind::Camera => vec![("cctv".to_owned(), Word::Password.generate(rng))],
        DeviceKind::Microwave | DeviceKind::Fridge => {
            vec![("iot".to_owned(), Word::Password.generate(rng))]
        }
        _ => {
            let count = rng.draw_in_range(MIN_GENERATED_USERS, MAX_GENERATED_USERS) as usize;
            let mut users: Vec<(String, String)> = Vec::with_capacity(count);

            while users.len() < count {
                let name = Word::Surname.generate(rng);

                if name != ROOT_USER && users.iter().all(|(used_name, _)| *used_name != name) {
                    users.push((name, Word::Password.generate(rng)));
                }
            }

            users
        }
    })
}

fn generate_computer_services(
    rng: &mut Rng,
    options: &ComputerOptions,
    device_kind: DeviceKind,
) -> Vec<(ServiceId, u16)> {
    let services: Vec<(ServiceId, u16)> = match &options.services {
        Some(names) => names
            .iter()
            .filter_map(|name| {
                ServiceId::from_name(name).map(|service| (service, service.default_port()))
            })
            .collect(),
        None => {
            let device_services: &[ServiceId] = match device_kind {
                DeviceKind::Camera => &[ServiceId::Http, ServiceId::Cam],
                DeviceKind::Microwave | DeviceKind::Fridge => &[ServiceId::SmartAppliance],
                DeviceKind::Smartphone => &[],
                _ => COMPUTER_SERVICES,
            };
            let mut pool = device_services.to_vec();
            let service_list = if matches!(device_kind, DeviceKind::Computer) {
                (0..rng.draw_in_range(1, MAX_SERVICES))
                    .map(|_| rng.take(&mut pool))
                    .collect()
            } else {
                pool
            };

            service_list
                .into_iter()
                .map(|service| (service, service.default_port()))
                .collect()
        }
    };

    services
}

pub(crate) fn generate_computer(
    rng: &mut Rng,
    lan_ip: &str,
    options: &ComputerOptions,
    device_kind: DeviceKind,
) -> (ComputerDraft, Vec<Port>) {
    let name = options
        .name
        .clone()
        .unwrap_or_else(|| Word::Username.generate(rng));
    let root_password = options
        .root_password
        .clone()
        .unwrap_or_else(|| Word::Password.generate(rng));
    let users = generate_computer_users(rng, options, device_kind);
    let services = generate_computer_services(rng, options, device_kind);
    let mut computer = ComputerDraft::new(&name, lan_ip);

    computer.kind = if options.is_switch {
        DeviceKind::Switch
    } else {
        device_kind
    };
    if matches!(device_kind, DeviceKind::Microwave | DeviceKind::Fridge) {
        let prefix = if device_kind == DeviceKind::Fridge {
            "FR"
        } else {
            "MI"
        };
        let model = format!(
            "{}/{prefix}{}",
            Word::Corporation.generate(rng),
            rng.next_u64()
        );
        let required_power =
            i32::try_from(rng.draw_in_range(600, 1500)).expect("the power range fits i32");
        let required_temperature =
            i32::try_from(rng.draw_in_range(20, 60)).expect("the temperature range fits i32");

        computer.smart = Some(SmartApplianceSettings::new(
            &model,
            required_power,
            required_temperature,
        ));
    }

    computer.hardware = Hardware::new_standard(
        STANDARD_RAM_MB,
        STANDARD_DISK_MB,
        &options.miner_hardware,
        vec![NetCard {
            part: Part::new(NETWORK_CARD),
            active: true,
            ..NetCard::new(false, false)
        }],
    );
    computer.users = std::iter::once(User::new(ROOT_USER, &root_password))
        .chain(users.iter().map(|(user, password)| {
            let mut user = User::new(user, password);

            user.deletable = true;

            user
        }))
        .collect();
    computer.processes = create_system_processes();
    build_filesystem(&mut computer);
    add_libraries(
        &mut computer,
        services.iter().map(|(service, _)| service.library()),
    );
    assign_libraries(&mut computer, rng);

    let mut used_ports = std::collections::BTreeSet::new();
    let ports: Vec<Port> = services
        .into_iter()
        .map(|(service, number)| {
            let mut number = number;

            while !used_ports.insert(number) {
                number = number.wrapping_add(1);
            }

            Port {
                number,
                service,
                version: service_version(&computer, service),
                closed: false,
                visible: true,
            }
        })
        .collect();

    computer.ports.clone_from(&ports);
    if device_kind == DeviceKind::Computer && rng.draw_in_range(0, 1) == 1 {
        let user = computer
            .users
            .get(1)
            .map_or(ROOT_USER, |user| user.name.as_str())
            .to_owned();

        computer.active_users.push(user);
    }

    (computer, ports)
}

/// Includes the closed, hidden HTTP service backing the router configuration page.
#[must_use]
pub fn generate_router_computer(
    rng: &mut Rng,
    kind: DeviceKind,
    local_ip: &str,
    root_password: &str,
    kernel: Library,
    http_version: &str,
) -> ComputerDraft {
    let mut computer = ComputerDraft {
        kind,
        users: vec![User::new(ROOT_USER, root_password)],
        ..ComputerDraft::new(ROUTER_NAME, local_ip)
    };

    build_filesystem(&mut computer);
    add_libraries(&mut computer, [ServiceId::Http.library()]);

    let fs = &mut computer.filesystem;

    if let Some(file) = fs.find_file(KERNEL_ROUTER_PATH, false) {
        fs.node_mut(file).library = Some(Box::new(kernel));
    }

    if let Some(file) = fs.find_file(&to_library_path(ServiceId::Http.library()), false) {
        let node = fs.node_mut(file);

        node.permissions = PermissionSet::parse("-rwxr-xr-x").expect("valid permissions");
        node.library = Some(Box::new(Library::generate(
            rng,
            LibraryKind::Http,
            http_version,
        )));
    }

    assign_libraries(&mut computer, rng);
    computer.ports.push(Port {
        number: ROUTER_PORT,
        service: ServiceId::Http,
        version: http_version.to_owned(),
        closed: true,
        visible: false,
    });

    computer
}

fn assign_libraries(computer: &mut ComputerDraft, rng: &mut Rng) {
    assign_libraries_with(computer, rng, generate_library_version);
}

pub fn assign_player_libraries(computer: &mut ComputerDraft, rng: &mut Rng) {
    assign_libraries_with(computer, rng, |_| FIRST_VERSION.to_owned());
}

fn assign_libraries_with(
    computer: &mut ComputerDraft,
    rng: &mut Rng,
    version: impl Fn(&mut Rng) -> String,
) {
    let fs = &mut computer.filesystem;
    let Some(lib) = fs.find_folder(LIBRARY_FOLDER, false) else {
        return;
    };

    for id in fs.files(lib).to_vec() {
        let node = fs.node(id);
        let is_library = node
            .data()
            .is_some_and(|data| data.kind == FileKind::Library)
            && node.library.is_none();
        let Some(kind) = LibraryKind::from_file_name(&node.name).filter(|_| is_library) else {
            continue;
        };
        let version = version(rng);
        let library = Library::generate(rng, kind, &version);

        fs.node_mut(id).library = Some(Box::new(library));
    }
}

fn service_version(computer: &ComputerDraft, service: ServiceId) -> String {
    computer
        .filesystem
        .find_library(&to_library_path(service.library()), false)
        .map_or_else(
            || FIRST_VERSION.to_owned(),
            |library| library.version.clone(),
        )
}
