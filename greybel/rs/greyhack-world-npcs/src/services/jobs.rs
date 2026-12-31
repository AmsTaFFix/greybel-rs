//! Grey Hack `NetworkLan`, `NpcInfo`, `NpcHiring`.

use greyhack_behaviour::{
    CompanyAlign, DEATH_DELAY_SECONDS, Gender, JobRole, NetworkAdmin, NetworkKind, NpcSchedule,
    Rng, Word, WorkPerformance, assign_role, draw_plate,
};
use greyhack_world_core::{ComputerId, NetworkId, PersonId, Result};

use crate::{NetworkCreation, NetworkRestoration, Npc, NpcJobChange, NpcSwitch};

/// Grey Hack `NetworkLan.FireNpc` failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireFailure {
    /// No NPC with that name belongs to the network.
    UnknownPerson,
    /// Dead, dying, or fired (Grey Hack `NpcInfo.IsUnavailableForWork`).
    Unavailable,
    /// The NPC was hired less than one month ago.
    HiredRecently,
}

/// Grey Hack `BankHelperServer.HireNpcServerRpc` failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HireFailure {
    /// Police roles cannot be hired.
    InvalidJob,
    NoVacancy(JobRole),
}

impl JobService {
    pub async fn assign_jobs(
        &self,
        network: NetworkId,
        npcs: &[(PersonId, ComputerId, String)],
    ) -> Result<()> {
        let Some(row) = self.networks.find_network(network).await? else {
            return Ok(());
        };
        let public_ip = self
            .networks
            .topology
            .read_network_public_ip(network)
            .await?;
        let mut rng = Rng::from_parts(self.world.seed(), &[&public_ip, "jobs"]);
        let mut roles = JobRole::list_available(row.kind == NetworkKind::Police).to_vec();

        for (person, _, user) in npcs {
            let Some(mut npc) = self.npcs.npc(*person).await? else {
                continue;
            };

            npc.job_role = assign_role(&mut roles, &mut rng);
            npc.license_plate = draw_plate(&self.world.world_seed(), &mut rng, &public_ip, user);
            self.npcs.save_npc_job(&npc).await?;
        }

        Ok(())
    }

    pub async fn set_npc_job(
        &self,
        npc: PersonId,
        role: JobRole,
        license_plate: Option<String>,
    ) -> Result<()> {
        let Some(mut row) = self.npcs.npc(npc).await? else {
            return Ok(());
        };

        row.job_role = role;
        row.license_plate = license_plate;

        self.npcs.save_npc_job(&row).await
    }

    pub async fn set_npc_work_performance(
        &self,
        npc: PersonId,
        work_performance: WorkPerformance,
    ) -> Result<()> {
        let Some(mut row) = self.npcs.npc(npc).await? else {
            return Ok(());
        };

        row.work_performance = work_performance;

        self.npcs.save_npc_job(&row).await
    }

    pub async fn set_npc_company_align(
        &self,
        npc: PersonId,
        company_align: CompanyAlign,
        day_zero_contact: Option<String>,
        zero_day_index: Option<u32>,
    ) -> Result<()> {
        let Some(mut row) = self.npcs.npc(npc).await? else {
            return Ok(());
        };

        row.company_align = company_align;
        row.day_zero_contact = day_zero_contact;
        row.zero_day_index = zero_day_index;

        self.npcs.save_npc_job(&row).await
    }

    /// Grey Hack `NpcInfo.SetRumor`.
    pub async fn set_npc_rumor(&self, npc: PersonId) -> Result<()> {
        let Some(mut row) = self.npcs.npc(npc).await? else {
            return Ok(());
        };

        row.rumor = true;

        self.npcs.save_npc_job(&row).await
    }

    pub async fn set_dead(&self, npc: &Npc) -> Result<bool> {
        self.set_unavailable(npc, false, Some(self.world.time_seconds()))
            .await
    }

    pub async fn schedule_death(&self, npc: &Npc) -> Result<bool> {
        self.set_unavailable(
            npc,
            false,
            Some(self.world.time_seconds() + DEATH_DELAY_SECONDS),
        )
        .await
    }

    pub async fn fire(&self, npc: &Npc) -> Result<bool> {
        self.set_unavailable(npc, true, None).await
    }

    pub async fn fire_npc(
        &self,
        public_ip: &str,
        user: &str,
    ) -> Result<Option<Result<(), FireFailure>>> {
        let Some(router) = self.networks.find_router_at(public_ip).await? else {
            return Ok(None);
        };
        let Some(npc) = self.npcs.npc_in_network(router.network, user).await? else {
            return Ok(Some(Err(FireFailure::UnknownPerson)));
        };

        if npc.is_unavailable_for_work() {
            return Ok(Some(Err(FireFailure::Unavailable)));
        }

        if npc.is_hired_recently(self.world.time_seconds()) {
            return Ok(Some(Err(FireFailure::HiredRecently)));
        }

        self.fire(&npc).await?;

        Ok(Some(Ok(())))
    }

    pub async fn hire_npc(
        &self,
        public_ip: &str,
        role: JobRole,
    ) -> Result<Option<Result<PersonId, HireFailure>>> {
        if role.code() > JobRole::Admin.code() {
            return Ok(Some(Err(HireFailure::InvalidJob)));
        }

        let Some(router) = self.networks.find_router_at(public_ip).await? else {
            return Ok(None);
        };
        let Some(computer) = self.npcs.npcs.close_job(router.network, role).await? else {
            return Ok(Some(Err(HireFailure::NoVacancy(role))));
        };
        let hire_time = self.world.time_seconds();
        let mut rng = Rng::from_parts(
            self.world.seed(),
            &[public_ip, role.game_name(), &hire_time.to_string()],
        );
        let colleagues = self.npcs.npcs_on(computer).await?;
        let mut user = Word::Surname.generate(&mut rng);

        while self.computers.find_user(computer, &user).await?.is_some() {
            user = Word::Surname.generate(&mut rng);
        }

        let password = Word::Password.generate(&mut rng);
        let account = match self
            .find_unavailable_npc(computer, role, &colleagues)
            .await?
        {
            Some(previous) => {
                self.npcs.remove_npc(&previous).await?;

                self.computers
                    .users
                    .replace_user(computer, &previous.user, &user, &password)
                    .await?
            }
            None => {
                self.computers
                    .users
                    .add_user(computer, &user, &password)
                    .await?
            }
        };

        if let Err(failure) = account {
            unreachable!("a new account of an unused name: {failure:?}");
        }

        let name = format!(
            "{} {user}",
            Gender::pick(&mut rng).draw_first_name(&mut rng)
        );
        let Some(person) = self.npcs.add_npc(computer, &user, &name, hire_time).await? else {
            unreachable!("the account was just added");
        };
        let Some(mut npc) = self.npcs.npc(person).await? else {
            unreachable!("the NPC was just added");
        };
        // Grey Hack `NpcHiring.GetNpcs`: day shift unless an available colleague works it.
        let is_day_shift = !colleagues.iter().any(|colleague| {
            !colleague.is_unavailable_for_work() && colleague.schedule.is_day_shift()
        });

        npc.job_role = role;
        npc.license_plate = draw_plate(&self.world.world_seed(), &mut rng, public_ip, &user);
        npc.hire_time = Some(hire_time);
        npc.schedule = NpcSchedule::new(&mut rng, is_day_shift);
        self.npcs.save_npc_job(&npc).await?;
        self.npcs
            .add_npc_phone(computer, person, &user, &mut rng)
            .await?;
        self.restores.rebuild_npc_computer(computer).await?;

        if role == JobRole::Admin {
            let admin = NetworkAdmin::draw(&mut rng);

            npc.work_performance = admin.work_performance;
            self.npcs.save_npc_job(&npc).await?;
            self.npcs
                .set_network_admin(router.network, Some(person), &admin)
                .await?;
            self.world.events().publish(crate::AdminArrival {
                network: router.network,
            });
        }

        self.world.events().publish(NpcJobChange {
            network: router.network,
        });

        Ok(Some(Ok(person)))
    }
}

impl JobService {
    /// Grey Hack `NetworkLan.HireNpc`.
    async fn find_unavailable_npc(
        &self,
        computer: ComputerId,
        role: JobRole,
        colleagues: &[Npc],
    ) -> Result<Option<Npc>> {
        Ok(self
            .computers
            .list_users(computer)
            .await?
            .into_iter()
            .find_map(|account| {
                colleagues
                    .iter()
                    .find(|npc| {
                        npc.user == account.name
                            && npc.is_unavailable_for_work()
                            && npc.job_role == role
                    })
                    .cloned()
            }))
    }

    pub async fn set_unavailable(
        &self,
        npc: &Npc,
        is_fired: bool,
        dead_at: Option<u64>,
    ) -> Result<bool> {
        if npc.is_unavailable_for_work() {
            return Ok(false);
        }

        let mut npc = npc.clone();

        npc.is_fired = is_fired;
        npc.dead_at = dead_at;
        self.npcs.save_npc_job(&npc).await?;

        if let Some(computer) = self.computers.find_computer(npc.computer).await? {
            self.npcs
                .npcs
                .open_job(computer.network, npc.job_role, npc.computer)
                .await?;

            // Grey Hack `NpcInfo.SetUnavailable`: syncs market data; a missing administrator costs guild ranking.
            self.world.events().publish(NpcJobChange {
                network: computer.network,
            });

            if npc.job_role == JobRole::Admin {
                self.world.events().publish(crate::AdminAbsence {
                    network: computer.network,
                });
            }
        }

        NpcSwitch::reschedule_with(
            &self.world,
            &self.scheduler,
            npc.person,
            dead_at.unwrap_or(self.world.time_seconds()),
        )
        .await?;

        Ok(true)
    }
}

pub struct JobService {
    pub(crate) world: greyhack_world_core::WorldRef,
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) npcs: greyhack_world_modules::Dep<crate::NpcService>,
    pub(crate) bank: greyhack_world_modules::Dep<greyhack_world_economy::Bank>,
    pub(crate) network_creation: greyhack_world_modules::Dep<dyn NetworkCreation>,
    pub(crate) restores: greyhack_world_modules::Dep<dyn NetworkRestoration>,
    pub(crate) scheduler: std::rc::Rc<greyhack_world_effects::Scheduler>,
}

impl JobService {
    pub(crate) fn new(
        world: &greyhack_world_core::WorldRef,
        registry: &std::rc::Rc<greyhack_world_modules::Registry>,
        scheduler: std::rc::Rc<greyhack_world_effects::Scheduler>,
    ) -> Self {
        Self {
            world: world.clone(),
            computers: registry.request(),
            networks: registry.request(),
            npcs: registry.request(),
            bank: registry.request(),
            network_creation: registry.request(),
            restores: registry.request(),
            scheduler,
        }
    }
}
