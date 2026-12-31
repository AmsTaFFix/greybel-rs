use greyhack_behaviour::{
    ACCIDENT_COOLDOWN_SECONDS, JobRole, NetworkKind, Rng, decode_license_plate_address,
    normalize_license_plate,
};
use greyhack_world_core::{ComputerId, NetworkId, PersonId, Result};
use greyhack_world_npcs::Npc;

use crate::services::appliance::ConnectionLoss;
use crate::{LocatedVehicle, TrafficNet, TrafficState};

impl From<ConnectionLoss> for TrafficFailure {
    fn from(failure: ConnectionLoss) -> Self {
        match failure {
            ConnectionLoss::ComputerUnavailable => Self::ComputerUnavailable,
            ConnectionLoss::NoInternet => Self::NoInternet,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrafficFailure {
    ComputerUnavailable,
    NoInternet,
    MissingPoliceNetwork,
    Cooldown,
    CameraShutdown,
    MissingWorkstation(String),
    IncorrectPassword,
    InvalidPlate,
    UnknownPlate,
    UnavailableDriver,
    CrownShield,
}

impl Traffic {
    pub async fn select_traffic_credentials(&self, network: NetworkId) -> Result<()> {
        let Some(row) = self.networks.find_network(network).await? else {
            return Ok(());
        };

        if row.kind != NetworkKind::Police {
            return Ok(());
        }

        let public_ip = self
            .networks
            .topology
            .read_network_public_ip(network)
            .await?;
        let mut rng = Rng::from_parts(self.world.seed(), &[&public_ip, "traffic credentials"]);
        let police: Vec<PersonId> = self
            .npcs
            .npcs_in(network)
            .await?
            .into_iter()
            .filter(|npc| JobRole::POLICE.contains(&npc.job_role))
            .map(|npc| npc.person)
            .collect();
        let credentials = if police.is_empty() {
            self.npcs.network_admin_person(network).await?
        } else {
            Some(*rng.pick(&police))
        };
        let mut traffic = self.smart_devices.traffic(network).await?;

        traffic.credentials = credentials;

        self.smart_devices.set_traffic(network, &traffic).await
    }

    pub async fn traffic(&self, network: NetworkId) -> Result<TrafficNet> {
        self.smart_devices.traffic(network).await
    }

    pub async fn save_traffic(&self, network: NetworkId, traffic: &TrafficNet) -> Result<()> {
        self.smart_devices.set_traffic(network, traffic).await
    }

    pub async fn traffic_credentials(&self, network: NetworkId) -> Result<Option<Npc>> {
        let person = match self.smart_devices.traffic(network).await?.credentials {
            Some(person) => Some(person),
            None => self.npcs.network_admin_person(network).await?,
        };

        Ok(match person {
            Some(person) => self.npcs.npc(person).await?,
            None => None,
        })
    }

    pub async fn camera_link_system(
        &self,
        computer: ComputerId,
    ) -> Result<std::result::Result<(), TrafficFailure>> {
        if let Err(failure) = self.resolve_camera_network(computer).await? {
            return Ok(Err(failure));
        }

        if self.has_traffic_cooldown() {
            return Ok(Err(TrafficFailure::Cooldown));
        }

        Ok(Ok(()))
    }

    pub async fn camera_credentials(
        &self,
        computer: ComputerId,
    ) -> Result<std::result::Result<Option<Npc>, TrafficFailure>> {
        let network = match self.resolve_camera_network(computer).await? {
            Ok(network) => network,
            Err(failure) => return Ok(Err(failure)),
        };

        Ok(Ok(self.traffic_credentials(network).await?))
    }

    pub async fn locate_vehicle_by_camera(
        &self,
        computer: ComputerId,
        plate: &str,
        password: &str,
        record_flag: bool,
    ) -> Result<std::result::Result<(), TrafficFailure>> {
        let network = match self.resolve_camera_network(computer).await? {
            Ok(network) => network,
            Err(failure) => return Ok(Err(failure)),
        };

        self.locate_vehicle(network, plate, password, record_flag)
            .await
    }

    pub async fn locate_vehicle(
        &self,
        police: NetworkId,
        plate: &str,
        password: &str,
        record_flag: bool,
    ) -> Result<Result<(), TrafficFailure>> {
        if self.has_traffic_cooldown() {
            return Ok(Err(TrafficFailure::Cooldown));
        }

        if self.smart_devices.traffic(police).await?.override_used_flag {
            return Ok(Err(TrafficFailure::CameraShutdown));
        }

        let Some(credentials) = self.traffic_credentials(police).await? else {
            return Ok(Err(TrafficFailure::MissingWorkstation(String::new())));
        };

        if !self.computers.has_computer(credentials.computer).await? {
            return Ok(Err(TrafficFailure::MissingWorkstation(credentials.name)));
        }

        let is_correct_password = self
            .computers
            .find_user(credentials.computer, &credentials.user)
            .await?
            .is_some_and(|user| user.password == password);

        if !is_correct_password {
            return Ok(Err(TrafficFailure::IncorrectPassword));
        }

        let Some(plate) = normalize_license_plate(plate) else {
            return Ok(Err(TrafficFailure::InvalidPlate));
        };
        let address = decode_license_plate_address(&self.world.world_seed(), &plate);
        let driver = match self.networks.find_router_at(&address).await? {
            Some(router) => self
                .npcs
                .npcs_in(router.network)
                .await?
                .into_iter()
                .find(|npc| {
                    npc.license_plate
                        .as_deref()
                        .is_some_and(|other| other.eq_ignore_ascii_case(&plate))
                }),
            None => None,
        };
        let Some(driver) = driver else {
            return Ok(Err(TrafficFailure::UnknownPlate));
        };

        if driver.job_role == JobRole::Admin
            && self.guilds.is_crown_shield_network(driver.computer).await?
        {
            return Ok(Err(TrafficFailure::CrownShield));
        }

        if driver.is_dead_or_fired(self.world.time_seconds())
            || !driver.schedule.is_in_transit(self.world.time_seconds())
        {
            return Ok(Err(TrafficFailure::UnavailableDriver));
        }

        if record_flag {
            self.world
                .world_mut()
                .state_mut::<TrafficState>()
                .located_vehicle = Some(LocatedVehicle {
                driver: driver.person,
                police,
            });
        }

        Ok(Ok(()))
    }

    pub async fn traffic_accident(&self) -> Result<bool> {
        let Some(car) = self
            .world
            .world_mut()
            .state_mut::<TrafficState>()
            .located_vehicle
        else {
            return Ok(false);
        };

        if self.has_traffic_cooldown() {
            return Ok(false);
        }

        let Some(driver) = self.npcs.npc(car.driver).await? else {
            return Ok(false);
        };

        if driver.job_role == JobRole::Admin
            && self.guilds.is_crown_shield_network(driver.computer).await?
        {
            return Ok(false);
        }

        if !driver.schedule.is_in_transit(self.world.time_seconds()) {
            return Ok(false);
        }

        let mut traffic = self.smart_devices.traffic(car.police).await?;

        if !traffic.override_enabled_flag || traffic.override_used_flag {
            return Ok(false);
        }

        traffic.override_used_flag = true;
        self.smart_devices.set_traffic(car.police, &traffic).await?;
        self.jobs.set_dead(&driver).await?;
        self.world
            .world_mut()
            .state_mut::<TrafficState>()
            .cooldown_deadline = Some(self.world.time_seconds() + ACCIDENT_COOLDOWN_SECONDS);

        Ok(true)
    }

    pub fn has_traffic_cooldown(&self) -> bool {
        self.world
            .world()
            .state_ref::<TrafficState>()
            .and_then(|state| state.cooldown_deadline)
            .is_some_and(|deadline| self.world.time_seconds() < deadline)
    }
}

impl Traffic {
    pub async fn resolve_camera_network(
        &self,
        computer: ComputerId,
    ) -> Result<std::result::Result<NetworkId, TrafficFailure>> {
        let device = match self.appliances.resolve_connected_computer(computer).await? {
            Ok(device) => device,
            Err(failure) => return Ok(Err(failure.into())),
        };

        if device.network_kind != NetworkKind::Police {
            return Ok(Err(TrafficFailure::MissingPoliceNetwork));
        }

        Ok(Ok(device.network))
    }
}

impl Traffic {
    pub async fn load_state(&self) -> Result<()> {
        let cooldown = self.smart_devices.traffic_cooldown().await?;

        self.world
            .world_mut()
            .state_mut::<TrafficState>()
            .cooldown_deadline = cooldown;

        Ok(())
    }

    pub async fn save_state(&self) -> Result<()> {
        let cooldown = self
            .world
            .world()
            .state_ref::<TrafficState>()
            .and_then(|state| state.cooldown_deadline);

        self.smart_devices.set_traffic_cooldown(cooldown).await
    }
}

pub struct Traffic {
    pub(crate) world: greyhack_world_core::WorldRef,
    pub(crate) smart_devices: std::rc::Rc<crate::storage::SmartDeviceRepository>,
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) jobs: greyhack_world_modules::Dep<greyhack_world_npcs::JobService>,
    pub(crate) guilds: greyhack_world_modules::Dep<greyhack_world_guilds::GuildService>,
    pub(crate) appliances: greyhack_world_modules::Dep<crate::ApplianceService>,
    pub(crate) npcs: greyhack_world_modules::Dep<greyhack_world_npcs::NpcService>,
}

impl Traffic {
    pub(crate) fn new(
        registry: &std::rc::Rc<greyhack_world_modules::Registry>,
        smart_devices: std::rc::Rc<crate::storage::SmartDeviceRepository>,
    ) -> Self {
        Self {
            world: registry.world::<greyhack_world_core::WorldRef>().clone(),
            smart_devices,
            computers: registry.request(),
            networks: registry.request(),
            jobs: registry.request(),
            guilds: registry.request(),
            appliances: registry.request(),
            npcs: registry.request(),
        }
    }
}

impl greyhack_world_core::PersistentState for Traffic {
    fn load_state<'a>(
        &'a self,
        _: &'a greyhack_world_core::WorldRef,
    ) -> greyhack_world_effects::BoxFuture<'a, greyhack_world_core::Result<()>> {
        Box::pin(async move { self.load_state().await })
    }

    fn save_state<'a>(
        &'a self,
        _: &'a greyhack_world_core::WorldRef,
    ) -> greyhack_world_effects::BoxFuture<'a, greyhack_world_core::Result<()>> {
        Box::pin(async move { self.save_state().await })
    }
}
