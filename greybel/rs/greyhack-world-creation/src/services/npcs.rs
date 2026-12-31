use greyhack_behaviour::{
    DeviceKind, Gender, JobRole, NPCS_PER_NETWORK, NetworkAdmin, NetworkKind, ROOT_USER, Rng,
    select_admin_candidates,
};
use greyhack_world_core::{ComputerId, LanPlace, PersonId, Result, RouterId};
use greyhack_world_libraries::ComputerDraft;

use crate::NetworkGenerationService;
use crate::generation::{ComputerOptions, computer};

impl NetworkGenerationService {
    pub async fn add_network_npcs(&self, computers: &[ComputerId], rng: &mut Rng) -> Result<()> {
        if computers.is_empty() {
            return Ok(());
        }

        // Repeated account picks still draw before being skipped, so later draws do not depend on repeats.
        let mut npc_users = std::collections::HashSet::new();
        let mut npcs = Vec::new();

        for _ in 0..rng.draw_in_range(*NPCS_PER_NETWORK.start(), *NPCS_PER_NETWORK.end()) {
            let computer = *rng.pick(computers);
            let users: Vec<String> = self
                .computers
                .list_users(computer)
                .await?
                .into_iter()
                .map(|user| user.name)
                .filter(|user| user != ROOT_USER)
                .collect();

            if users.is_empty() {
                continue;
            }

            let user = rng.pick(&users).clone();
            let name = format!("{} {user}", Gender::pick(rng).draw_first_name(rng));

            // One extra draw per NPC makes later generation independent of NPC switch timing.
            rng.skip(1);

            let next_switch_time = self.world.time_seconds();

            if !npc_users.insert((computer, user.clone())) {
                continue;
            }

            if let Some(npc) = self
                .npcs
                .add_npc(computer, &user, &name, next_switch_time)
                .await?
            {
                npcs.push((npc, computer, user.clone()));
                self.npcs.add_npc_phone(computer, npc, &user, rng).await?;
            }
        }

        let Some(network) = self
            .computers
            .find_computer(computers[0])
            .await?
            .map(|computer| computer.network)
        else {
            return Ok(());
        };

        self.jobs.assign_jobs(network, &npcs).await?;
        self.select_admin(&npcs).await?;

        self.traffic.select_traffic_credentials(network).await
    }

    pub async fn add_phone(
        &self,
        owner: ComputerId,
        npc: PersonId,
        options: &ComputerOptions,
    ) -> Result<Option<ComputerId>> {
        let Some(owner) = self.computers.find_computer(owner).await? else {
            return Ok(None);
        };
        let Some(lan) = self.networks.lan.build_lan(owner.network).await? else {
            return Ok(None);
        };
        let Some(main) = self
            .networks
            .topology
            .find_main_router(owner.network)
            .await?
        else {
            return Ok(None);
        };
        let gateway = match lan.find(&owner.gateway) {
            Some(node) if lan.node(node).kind == DeviceKind::Router => {
                self.networks
                    .find_router(RouterId::from_computer(lan.node(node).key))
                    .await?
            }
            _ => None,
        };
        let device = gateway
            .filter(|router| router.essid.is_some())
            .unwrap_or_else(|| main.clone());
        let address = lan.find_phone_address(&device.local_ip);
        let mut draft = self.generate_phone(&main.public_ip, &address, options);

        draft.npc_owner = Some(npc);
        self.updates
            .start_with_reported_libraries(owner.network, &mut draft)
            .await?;

        let place = LanPlace::new_computer(device.id.computer(), main.id, &device.local_ip);
        let phone = self
            .libraries
            .insert_full_computer(&draft, owner.network, &place)
            .await?;

        if let Some(smart) = &draft.smart {
            self.appliances
                .save_smart_settings(phone, Some(smart))
                .await?;
        }

        self.add_clock_program(phone).await?;

        Ok(Some(phone))
    }

    #[must_use]
    pub fn generate_phone(
        &self,
        public_ip: &str,
        local_ip: &str,
        options: &ComputerOptions,
    ) -> ComputerDraft {
        let mut rng = Rng::from_parts(self.world.seed(), &[public_ip, local_ip]);

        computer::generate_computer(&mut rng, local_ip, options, DeviceKind::Smartphone).0
    }
}

impl NetworkGenerationService {
    pub async fn select_admin(&self, npcs: &[(PersonId, ComputerId, String)]) -> Result<()> {
        let Some((_, first, _)) = npcs.first() else {
            return Ok(());
        };
        let Some(row) = self.computers.find_computer(*first).await? else {
            return Ok(());
        };
        let Some(network) = self.networks.find_network(row.network).await? else {
            return Ok(());
        };

        if network.kind == NetworkKind::RentServer {
            return Ok(());
        }

        let computers: Vec<ComputerId> = npcs.iter().map(|(_, computer, _)| *computer).collect();
        let candidates: Vec<&(PersonId, ComputerId, String)> = select_admin_candidates(&computers)
            .into_iter()
            .map(|index| &npcs[index])
            .collect();

        let public_ip = self.networks.topology.read_public_ip(*first).await?;
        let mut rng = Rng::from_parts(self.world.seed(), &[&public_ip, "admin"]);
        let (person, _, _) = *rng.pick(&candidates);
        let admin = NetworkAdmin::draw(&mut rng);

        if let Some(mut npc) = self.npcs.npc(*person).await? {
            npc.job_role = JobRole::Admin;
            npc.work_performance = admin.work_performance;
            self.npcs.save_npc_job(&npc).await?;
        }

        self.npcs
            .set_network_admin(row.network, Some(*person), &admin)
            .await
    }
}
