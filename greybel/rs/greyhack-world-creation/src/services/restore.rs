use greyhack_behaviour::{
    DOWNLOADS_PATH, DeviceKind, FileData, FileKind, LIBRARY_FOLDER, NetworkKind, PASSWD_PATH,
    PermissionSet, ROOT_USER, SYSTEM_LOG_PATH, ServiceId, WEBSITE_PATH, bank_config_path,
    is_device, mail_config_path, path, to_library_path,
};
use greyhack_world_core::storage::nodes::NodeSpec;
use greyhack_world_core::{ComputerId, Network, Node, PersonId, Result, Router, User};
use greyhack_world_libraries::{ComputerDraft, NodeDraft};
use greyhack_world_missions::MissionPlacement;

use super::mission_drafts::rename_account;
use crate::generation::ComputerOptions;
use crate::generation::lan::{ComputerPlan, LanPlan};

impl RestoreService {
    async fn restore_routers(
        &self,
        main: &Router,
        plan: Option<&LanPlan>,
        network: greyhack_world_core::NetworkId,
    ) -> Result<()> {
        for router in self.networks.list_routers_of(network).await? {
            let computer = router.id.computer();

            for port in self.computers.list_ports(computer).await? {
                if port.service != ServiceId::Http {
                    self.computers
                        .remove_service_ports(computer, port.service)
                        .await?;
                }
            }

            if router.id != main.id {
                self.networks.clear_port_forwards(router.id).await?;
            }

            let rules = plan
                .as_ref()
                .and_then(|plan| {
                    plan.devices
                        .iter()
                        .find(|device| device.local_ip == router.local_ip)
                })
                .map(|device| device.firewall.clone())
                .unwrap_or_default();
            let mut active_router = router.clone();

            active_router.firewall_active = true;
            self.networks.save_router(&active_router).await?;
            self.networks.clear_firewall(router.id).await?;

            for rule in rules {
                self.networks.insert_firewall_rule(router.id, &rule).await?;
            }
        }

        Ok(())
    }

    async fn restore_main_forwards(
        &self,
        main: &Router,
        plan: Option<&LanPlan>,
        main_computers: &[ComputerId],
        network: greyhack_world_core::NetworkId,
    ) -> Result<()> {
        self.networks.clear_port_forwards(main.id).await?;

        match &plan {
            Some(plan) => {
                for forward in &plan.forwards {
                    if let Some(target) = self
                        .networks
                        .topology
                        .find_device(network, &forward.lan_ip)
                        .await?
                    {
                        self.networks
                            .insert_port_forward(main.id, forward.number, target, forward.port)
                            .await?;
                    }
                }
            }
            None => {
                for &computer_id in main_computers {
                    for port in self.computers.list_ports(computer_id).await? {
                        let _ = self
                            .networks
                            .insert_port_forward(main.id, port.number, computer_id, port.number)
                            .await?;
                    }
                }
            }
        }

        Ok(())
    }

    pub async fn restore_admin_network(&self, admin_computer: ComputerId) -> Result<()> {
        let Some(computer) = self.computers.find_computer(admin_computer).await? else {
            return Ok(());
        };
        let Some(main) = self
            .networks
            .topology
            .find_main_router(computer.network)
            .await?
        else {
            return Ok(());
        };
        let Some(network) = self.networks.find_network(computer.network).await? else {
            return Ok(());
        };

        if self
            .networks
            .topology
            .find_computer(self.world.player())
            .await?
            .is_some_and(|player| player.network == network.id)
        {
            return Ok(());
        }

        let plan = self.find_lan_plan(&main, &network).await?;
        let main_computers = self.computers.list_computer_ids_of(main.id).await?;
        let primary_computer = main_computers.first().copied();

        for row in self.computers.list_computers_in(network.id).await? {
            if row.kind == DeviceKind::Smartphone {
                if let Some(owner) = row.npc_owner {
                    self.restore_npc_computer(
                        &main,
                        row.id,
                        &OriginalSource::Phone { owner },
                        Regeneration::Restore,
                    )
                    .await?;
                }

                continue;
            }

            if is_device(row.kind) || self.npcs.npcs_on(row.id).await?.is_empty() {
                continue;
            }

            let Some(original) =
                Self::find_original_source(plan.as_ref(), primary_computer == Some(row.id), &row)
            else {
                continue;
            };

            self.restore_npc_computer(&main, row.id, &original, Regeneration::Restore)
                .await?;
        }

        self.restore_routers(&main, plan.as_ref(), network.id)
            .await?;

        self.restore_main_forwards(&main, plan.as_ref(), &main_computers, network.id)
            .await?;

        Ok(())
    }

    /// Grey Hack `NetworkLan.HireNpc`: `Database.DeleteComputer` and `Router.GeneraLanPc` discard computer changes.
    pub async fn rebuild_npc_computer(&self, computer: ComputerId) -> Result<()> {
        let Some(row) = self.computers.find_computer(computer).await? else {
            return Ok(());
        };
        let Some(main) = self.networks.topology.find_main_router(row.network).await? else {
            return Ok(());
        };
        let Some(network) = self.networks.find_network(row.network).await? else {
            return Ok(());
        };
        let plan = self.find_lan_plan(&main, &network).await?;
        let primary_computer = self
            .computers
            .list_computer_ids_of(main.id)
            .await?
            .first()
            .copied();
        let Some(original) =
            Self::find_original_source(plan.as_ref(), primary_computer == Some(row.id), &row)
        else {
            return Ok(());
        };

        self.restore_npc_computer(&main, row.id, &original, Regeneration::Hire)
            .await
    }
}

impl RestoreService {
    async fn restore_computer_content(
        &self,
        main: &Router,
        computer_id: ComputerId,
        row: &mut greyhack_world_core::Computer,
        draft: &ComputerDraft,
        original: &OriginalSource,
        nodes_to_retain: &[Node],
    ) -> Result<()> {
        self.computers.clear_computer_contents(computer_id).await?;

        row.kind = draft.kind;
        row.name.clone_from(&draft.name);
        row.local_ip.clone_from(&draft.local_ip);
        row.next_pid = draft.next_pid;
        self.computers.save_computer(row).await?;
        self.computers
            .insert_hardware(computer_id, &draft.hardware)
            .await?;
        for process in &draft.processes {
            self.computers.insert_process(computer_id, process).await?;
        }

        self.libraries
            .insert_full_filesystem(computer_id, &draft.filesystem)
            .await?;
        for port in &draft.ports {
            let library = self
                .files
                .resolve_library_row(port.service.library_kind(), &port.version)
                .await?;

            self.computers
                .insert_port(computer_id, port, library)
                .await?;
            self.installs
                .install_service(computer_id, port.service, &port.version)
                .await?;
        }

        if let Some(kind) = self
            .networks
            .settings
            .find_network(row.network)
            .await?
            .map(|network| network.kind)
        {
            self.installs.configure_shop(computer_id, kind).await?;
        }

        if let OriginalSource::Plan(entry) = original
            && let (computer_plan, Some(mission), _) = &**entry
            && mission.assignment_at(&computer_plan.local_ip).is_some()
        {
            self.mission_placement
                .add_mission_files_over_services(
                    computer_id,
                    &main.public_ip,
                    computer_plan,
                    mission,
                    draft,
                )
                .await?;
        }

        for user in &draft.active_users {
            self.computers.insert_session(computer_id, user).await?;
        }

        self.appliances
            .save_smart_settings(computer_id, draft.smart.as_ref())
            .await?;
        for node in nodes_to_retain {
            self.restore_node_copy(node).await?;
        }

        Ok(())
    }

    async fn find_lan_plan(&self, main: &Router, network: &Network) -> Result<Option<LanPlan>> {
        let zero_day_open = self
            .networks
            .find_mission_contact(network.id)
            .await?
            .is_some();
        let (_, plan) = self.network_generation.generate_lan_plan(
            &main.public_ip,
            network.kind,
            network.has_plan,
            zero_day_open,
        );

        Ok(plan)
    }

    fn find_original_source(
        plan: Option<&LanPlan>,
        is_primary: bool,
        row: &greyhack_world_core::Computer,
    ) -> Option<OriginalSource> {
        match plan {
            Some(plan) => computer_at(plan, &row.local_ip).map(|computer_plan| {
                OriginalSource::Plan(Box::new((
                    computer_plan.clone(),
                    plan.mission.clone(),
                    plan.kind,
                )))
            }),
            None => Some(OriginalSource::Draw {
                primary: is_primary,
            }),
        }
    }

    /// Grey Hack `NpcComputer` draws passwords in `NetworkLan.npcUserNames` order (`Computer.AddUser`).
    /// Hires reuse the passwords of vacant generated accounts.
    fn place_hires(
        draft: &mut ComputerDraft,
        accounts: &[User],
        npcs: &[greyhack_world_npcs::Npc],
    ) {
        let draft_names: Vec<String> = draft
            .users
            .iter()
            .filter(|user| user.name != ROOT_USER)
            .map(|user| user.name.clone())
            .collect();
        let mut vacant_names = draft_names
            .iter()
            .filter(|name| !accounts.iter().any(|account| account.name == **name))
            .cloned()
            .collect::<Vec<_>>()
            .into_iter();
        let hires = accounts.iter().filter(|account| {
            !draft_names.contains(&account.name) && npcs.iter().any(|npc| npc.user == account.name)
        });

        for hire in hires {
            match vacant_names.next() {
                Some(previous) => rename_account(draft, &previous, &hire.name, None),
                None => Self::append_account(draft, hire),
            }
        }
    }

    fn append_account(draft: &mut ComputerDraft, account: &User) {
        let mut user = User::new(&account.name, &account.password);

        user.deletable = true;
        draft.users.push(user);

        if let Some(home) = draft.filesystem.find_folder("/home", false) {
            let folder = draft.filesystem.add(
                home,
                NodeDraft::new_folder(&account.name, &account.name, PermissionSet::HOME_FOLDER),
            );

            User::add_home_folders(
                &mut draft.filesystem,
                folder,
                &account.name,
                PermissionSet::GROUP_FOLDER,
            );
        }

        draft.write_passwd(true);
    }

    async fn create_original_computer_draft(
        &self,
        main: &Router,
        row: &greyhack_world_core::Computer,
        original: &OriginalSource,
        old_users: &[User],
    ) -> Result<ComputerDraft> {
        let kind = self
            .networks
            .find_network(row.network)
            .await?
            .map_or(NetworkKind::Unknown, |network| network.kind);

        Ok(match original {
            OriginalSource::Plan(entry) => {
                let (computer_plan, mission, planned_kind) = &**entry;

                self.network_generation.draft_from_plan(
                    &main.public_ip,
                    computer_plan,
                    *planned_kind,
                    mission.as_ref(),
                )
            }
            OriginalSource::Draw { primary } => {
                let options = ComputerOptions::from_kind(kind, *primary);

                self.network_generation
                    .generate_computer(
                        (&main.public_ip, &row.local_ip),
                        &options,
                        row.kind,
                        kind,
                        row.kind == DeviceKind::Computer,
                    )
                    .0
            }
            OriginalSource::Phone { owner } => {
                let users = old_users
                    .iter()
                    .filter(|user| user.name != ROOT_USER)
                    .map(|user| (user.name.clone(), user.password.clone()))
                    .collect();
                let mut draft = self.network_generation.generate_phone(
                    &main.public_ip,
                    &row.local_ip,
                    &ComputerOptions {
                        users: Some(users),
                        ..ComputerOptions::default()
                    },
                );

                draft.npc_owner = Some(*owner);

                draft
            }
        })
    }

    pub(crate) async fn restore_npc_computer(
        &self,
        main: &Router,
        computer_id: ComputerId,
        original: &OriginalSource,
        regeneration: Regeneration,
    ) -> Result<()> {
        let Some(mut row) = self.computers.find_computer(computer_id).await? else {
            return Ok(());
        };
        let old_users = self.computers.list_users(computer_id).await?;
        let npcs = match original {
            OriginalSource::Phone { owner } => self.npcs.npc(*owner).await?.into_iter().collect(),
            _ => self.npcs.npcs_on(computer_id).await?,
        };
        let mut nodes_to_retain = Vec::new();
        let mut nodes_to_retain_paths: Vec<String> = Vec::new();

        // Grey Hack `RedGlobal.AdminRevertComputer` carries the record databases and the system log over.
        if regeneration == Regeneration::Restore {
            nodes_to_retain_paths.extend(
                [
                    ServiceId::Employees,
                    ServiceId::Students,
                    ServiceId::Criminals,
                ]
                .map(|service| service.config_path().to_owned()),
            );
            nodes_to_retain_paths.push(SYSTEM_LOG_PATH.to_owned());
        }

        for npc in &npcs {
            nodes_to_retain_paths.push(mail_config_path(&npc.user));
            nodes_to_retain_paths.push(bank_config_path(&npc.user));
        }

        for path in nodes_to_retain_paths {
            if let Some(node) = self.files.find_node_at(computer_id, &path).await? {
                nodes_to_retain.push(node);
            }
        }

        let mut draft = self
            .create_original_computer_draft(main, &row, original, &old_users)
            .await?;

        if !matches!(original, OriginalSource::Phone { .. }) {
            Self::place_hires(&mut draft, &old_users, &npcs);
        }

        self.updates
            .start_with_reported_libraries(row.network, &mut draft)
            .await?;

        if regeneration == Regeneration::Restore {
            if !self.has_npc_computer_changes(&row, &draft, &npcs).await? {
                return Ok(());
            }

            draft.reboot_end = row.reboot_end;
        }

        draft.active_users = match original {
            OriginalSource::Phone { .. } => self.computers.list_sessions(computer_id).await?,
            _ => npcs
                .iter()
                .filter(|npc| npc.online)
                .map(|npc| npc.user.clone())
                .collect(),
        };
        for user in &mut draft.users {
            user.person = old_users
                .iter()
                .find(|old_user| old_user.name == user.name)
                .and_then(|old_user| old_user.person);
        }

        // Existing user rows are updated in place because deleting them cascades to their NPCs.
        for user in &draft.users {
            if self
                .computers
                .find_user(computer_id, &user.name)
                .await?
                .is_some()
            {
                self.computers.save_user(computer_id, user).await?;
            } else {
                self.computers.insert_user(computer_id, user).await?;
            }
        }

        for old_user in old_users {
            if !draft.users.iter().any(|user| user.name == old_user.name) {
                self.computers
                    .remove_user(computer_id, &old_user.name)
                    .await?;
            }
        }

        self.restore_computer_content(
            main,
            computer_id,
            &mut row,
            &draft,
            original,
            &nodes_to_retain,
        )
        .await?;

        if let OriginalSource::Phone { .. } = original {
            self.network_generation
                .add_clock_program(computer_id)
                .await?;
        }

        Ok(())
    }

    pub async fn has_npc_computer_changes(
        &self,
        row: &greyhack_world_core::Computer,
        draft: &ComputerDraft,
        npcs: &[greyhack_world_npcs::Npc],
    ) -> Result<bool> {
        if row.is_rebooting(self.world.time_seconds()) {
            return Ok(true);
        }

        let Some(library_folder) = self.files.find_node_at(row.id, LIBRARY_FOLDER).await? else {
            return Ok(true);
        };

        if self
            .files
            .list_children(row.id, library_folder.id)
            .await?
            .is_empty()
        {
            return Ok(true);
        }

        for port in &draft.ports {
            if self
                .computers
                .find_service_port(row.id, port.service)
                .await?
                .is_none()
            {
                return Ok(true);
            }

            let library_path = to_library_path(port.service.library());

            if self
                .files
                .find_node_at(row.id, &library_path)
                .await?
                .is_none_or(|node| {
                    node.data()
                        .is_none_or(|data| data.kind != FileKind::Library)
                })
            {
                return Ok(true);
            }
        }

        let website_path = WEBSITE_PATH;

        if let Some(original_node) = draft
            .filesystem
            .find_file(website_path, true)
            .map(|id| draft.filesystem.node(id))
        {
            let current_node = self.files.find_node_at(row.id, website_path).await?;

            if current_node.as_ref().and_then(Node::data) != original_node.data() {
                return Ok(true);
            }
        }

        for folder in ["/bin", "/usr/bin", DOWNLOADS_PATH] {
            let Some(expected_folder) = draft.filesystem.find_folder(folder, true) else {
                continue;
            };

            for child in draft.filesystem.children(expected_folder) {
                let original_node = draft.filesystem.node(child);

                if !original_node.data().is_some_and(FileData::is_binary) {
                    continue;
                }

                let path = greyhack_behaviour::path::join(folder, &original_node.name);
                let current_node = self.files.find_node_at(row.id, &path).await?;

                if current_node.as_ref().is_none_or(|current_node| {
                    !current_node.symlink.is_empty() || current_node.data() != original_node.data()
                }) {
                    return Ok(true);
                }
            }
        }

        for npc in npcs {
            if self
                .files
                .find_node_at(row.id, &path::home(&npc.user))
                .await?
                .is_none_or(|node| !node.is_folder())
            {
                return Ok(true);
            }
        }

        let users = self.computers.list_users(row.id).await?;
        let expected_passwd = User::format_passwd(&users);
        let has_matching_passwd = self
            .files
            .find_node_at(row.id, PASSWD_PATH)
            .await?
            .and_then(|node| node.data().cloned())
            .is_some_and(|data| {
                let content = data.content.strip_suffix('\n').unwrap_or(&data.content);

                content == expected_passwd && !data.is_binary()
            });

        Ok(!has_matching_passwd)
    }

    pub async fn restore_node_copy(&self, node: &Node) -> Result<()> {
        let parent_path = greyhack_behaviour::path::parent(&node.path);
        let Some(parent) = self.files.find_node_at(node.computer, parent_path).await? else {
            return Ok(());
        };

        if let Some(current) = self.files.find_node_at(node.computer, &node.path).await? {
            self.files.remove_node(node.computer, current.id).await?;
        }

        let name = node.path.rsplit('/').next().unwrap_or(&node.path);

        self.files
            .insert_node(
                node.computer,
                Some((parent.id, parent_path)),
                name,
                &NodeSpec::from_node(node),
            )
            .await?;

        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Regeneration {
    /// Grey Hack `RedGlobal.AdminRevertComputer`.
    Restore,
    /// Grey Hack `NetworkLan.HireNpc`.
    Hire,
}

pub(crate) enum OriginalSource {
    Plan(Box<(ComputerPlan, Option<MissionPlacement>, NetworkKind)>),
    Draw { primary: bool },
    Phone { owner: PersonId },
}

fn computer_at<'p>(plan: &'p LanPlan, local_ip: &str) -> Option<&'p ComputerPlan> {
    plan.devices
        .iter()
        .flat_map(|device| &device.computers)
        .find(|computer| computer.local_ip == local_ip)
}

pub struct RestoreService {
    pub(crate) world: greyhack_world_core::WorldRef,
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) mission_placement: greyhack_world_modules::Dep<crate::MissionPlacementService>,
    pub(crate) network_generation: greyhack_world_modules::Dep<crate::NetworkGenerationService>,
    pub(crate) updates: greyhack_world_modules::Dep<greyhack_world_libraries::UpdateService>,
    pub(crate) installs: greyhack_world_modules::Dep<greyhack_world_services::InstallService>,
    pub(crate) libraries: greyhack_world_modules::Dep<greyhack_world_libraries::LibraryService>,
    pub(crate) npcs: greyhack_world_modules::Dep<greyhack_world_npcs::NpcService>,
    pub(crate) appliances:
        greyhack_world_modules::Dep<greyhack_world_smart_devices::ApplianceService>,
}

impl RestoreService {
    pub(crate) fn new(registry: &std::rc::Rc<greyhack_world_modules::Registry>) -> Self {
        Self {
            world: registry.world::<greyhack_world_core::WorldRef>().clone(),
            computers: registry.request(),
            files: registry.request(),
            networks: registry.request(),
            mission_placement: registry.request(),
            network_generation: registry.request(),
            updates: registry.request(),
            installs: registry.request(),
            libraries: registry.request(),
            npcs: registry.request(),
            appliances: registry.request(),
        }
    }
}
