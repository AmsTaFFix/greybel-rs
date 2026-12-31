use greyhack_behaviour::{
    DeviceKind, FileData, FileKind, LibraryKind, NetworkKind, PermissionSet, ROOT_USER, Rng,
    STARTUP_FILES, ServiceId, StartupContent,
};
use greyhack_world_core::{Port, User};
use greyhack_world_creation::{
    DeviceLayout, ForwardLayout, LanNodeLayout, NetworkLayout, generate_router_computer,
};
use greyhack_world_libraries::{ComputerDraft, Library, NodeDraft, RouterDraft};

fn create_router(kind: DeviceKind, local_ip: &str) -> RouterDraft {
    let kernel = Library {
        kind: LibraryKind::KernelRouter,
        version: "1.0.0".to_owned(),
        zones: Vec::new(),
    };

    RouterDraft {
        essid: None,
        bssid: None,
        wifi_password: "wifi".to_owned(),
        firewall_rules: Vec::new(),
        firewall_active: true,
        computer: Box::new(generate_router_computer(
            &mut Rng::new(1),
            kind,
            local_ip,
            "root",
            kernel,
            "1.0.0",
        )),
    }
}

pub fn add_startup_files(computer: &mut ComputerDraft) {
    let filesystem = &mut computer.filesystem;
    let root = filesystem.root();

    for (path, _) in STARTUP_FILES {
        let (folder, name) = path.rsplit_once('/').expect("an absolute path");
        let parent = filesystem.find_folder(folder, false).unwrap_or_else(|| {
            filesystem.add(
                root,
                NodeDraft::new_folder(
                    folder.trim_start_matches('/'),
                    ROOT_USER,
                    PermissionSet::from_folder_flag(true),
                ),
            )
        });
        let permissions = PermissionSet::from_folder_flag(false);
        let node = match StartupContent::from_path(path) {
            StartupContent::Library => {
                let data = FileData {
                    kind: FileKind::Library,
                    ..FileData::default()
                };
                let mut node = NodeDraft::new_file(name, ROOT_USER, permissions, data);

                node.library = Some(Box::new(Library {
                    kind: LibraryKind::from_file_name(name).expect("a library"),
                    version: "1.0.0".to_owned(),
                    zones: Vec::new(),
                }));

                node
            }
            StartupContent::Text => {
                NodeDraft::new_file(name, ROOT_USER, permissions, FileData::from_text(""))
            }
            StartupContent::Binary => {
                let data = FileData {
                    kind: FileKind::Binary,
                    ..FileData::default()
                };

                NodeDraft::new_file(name, ROOT_USER, permissions, data)
            }
        };

        filesystem.add(parent, node);
    }
}

fn create_computer(name: &str, local_ip: &str, is_player: bool) -> Box<ComputerDraft> {
    Box::new(ComputerDraft {
        is_player,
        users: vec![User::new("root", "root"), User::new("alice", "secret")],
        ..ComputerDraft::new(name, local_ip)
    })
}

pub fn create_layout() -> NetworkLayout {
    let mut server = create_computer("server", "172.16.3.7", false);

    server.ports.push(Port {
        number: 22,
        service: ServiceId::Ssh,
        version: "1.0.0".to_owned(),
        closed: false,
        visible: true,
    });

    let create_node = |parent: Option<usize>, gateway: &str, device: DeviceLayout| LanNodeLayout {
        parent,
        gateway: gateway.to_owned(),
        device,
    };

    NetworkLayout {
        kind: NetworkKind::Residential,
        public_ip: "45.45.45.45".to_owned(),
        position: greyhack_behaviour::calculate_position_for_ip("45.45.45.45"),
        domain: String::new(),
        contact: None,
        admin: None,
        inactive: false,
        net_speed: greyhack_behaviour::DEFAULT_NET_SPEED,
        has_rental_admin: false,
        library_choices: Vec::new(),
        nodes: vec![
            create_node(
                None,
                "",
                DeviceLayout::Router {
                    draft: create_router(DeviceKind::Router, "192.168.1.1"),
                    ports: Vec::new(),
                    forwards: vec![ForwardLayout {
                        number: 2222,
                        lan_ip: "172.16.3.7".to_owned(),
                        port: 22,
                    }],
                },
            ),
            create_node(
                Some(0),
                "192.168.1.1",
                DeviceLayout::Computer(create_computer("test", "192.168.1.6", true)),
            ),
            create_node(
                Some(0),
                "",
                DeviceLayout::Router {
                    draft: create_router(DeviceKind::Router, "172.16.3.1"),
                    ports: Vec::new(),
                    forwards: Vec::new(),
                },
            ),
            create_node(Some(2), "172.16.3.1", DeviceLayout::Computer(server)),
            create_node(Some(2), "", DeviceLayout::Hub),
            create_node(
                Some(4),
                "172.16.3.1",
                DeviceLayout::Computer(create_computer("hub pc", "172.16.3.9", false)),
            ),
        ],
    }
}
