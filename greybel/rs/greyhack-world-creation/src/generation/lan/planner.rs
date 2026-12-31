use greyhack_behaviour::{
    DeviceDraw, DeviceKind, NetworkKind, ROUTER_PORT, Rng, ServiceId, WorldSeed,
};
use greyhack_world_missions::{MissionPlacement, MissionRequest};

use self::addresses::parse;
use super::{DevicePlan, LanPlan, PoolService};
use crate::ForwardLayout;

pub(crate) mod addresses;
pub(crate) mod computers;
pub(crate) mod devices;
pub(crate) mod mission;
pub(crate) mod post_generation;
pub(crate) mod services;

/// References a planned computer by device index and per-device computer index.
type ComputerRef = (usize, usize);

pub(super) struct Planner<'r> {
    rng: &'r mut Rng,
    world_seed: &'r WorldSeed,
    public_ip: &'r str,
    kind: NetworkKind,
    max_devices: u32,
    total_devices: u32,
    devices: Vec<DevicePlan>,
    /// Configuration port first, then forwards.
    forward_table: Vec<ForwardLayout>,
    subnets: Vec<String>,
    cursor: [u32; 4],
    last_device: usize,
    public_services: Vec<PoolService>,
    private_services: Vec<PoolService>,
    /// Gateway computers awaiting routers, with their hub computer counts.
    pending_gateways: Vec<(ComputerRef, u32)>,
    pending_hub: Vec<ComputerRef>,
    denied_devices: Vec<usize>,
    /// Existing forwards to these addresses do not follow readdressing.
    router_forward_addresses: Vec<String>,
    device_draw: DeviceDraw,
    mission: Option<MissionRequest>,
    placement: Option<MissionPlacement>,
}

const fn max_devices(kind: NetworkKind) -> u32 {
    match kind {
        NetworkKind::RentServer => 0,
        NetworkKind::Police
        | NetworkKind::University
        | NetworkKind::Bank
        | NetworkKind::Neurobox => 20,
        NetworkKind::MailService
        | NetworkKind::HackShop
        | NetworkKind::ComputerShop
        | NetworkKind::HardwareManufacturer
        | NetworkKind::CurrencyCreation => 10,
        _ => 5,
    }
}

impl<'r> Planner<'r> {
    pub(super) fn new(
        rng: &'r mut Rng,
        world_seed: &'r WorldSeed,
        public_ip: &'r str,
        kind: NetworkKind,
        router_ip: &str,
        mission: Option<MissionRequest>,
    ) -> Self {
        let router = parse(router_ip);

        let mission_kind = mission.as_ref().and_then(MissionRequest::network_kind);

        Self {
            max_devices: max_devices(kind),
            total_devices: 0,
            devices: vec![DevicePlan::new(DeviceKind::Router, router_ip, None)],
            forward_table: vec![ForwardLayout {
                number: ROUTER_PORT,
                lan_ip: router_ip.to_owned(),
                port: ROUTER_PORT,
            }],
            subnets: vec![format!("{}.{}.{}.0", router[0], router[1], router[2])],
            cursor: router,
            last_device: 0,
            public_services: Vec::new(),
            private_services: [ServiceId::Ssh, ServiceId::Ftp]
                .into_iter()
                .map(|service| PoolService {
                    service,
                    chance: 0,
                    closed: false,
                })
                .collect(),
            pending_gateways: Vec::new(),
            pending_hub: Vec::new(),
            denied_devices: Vec::new(),
            router_forward_addresses: Vec::new(),
            device_draw: DeviceDraw::default(),
            mission,
            placement: None,
            rng,
            world_seed,
            public_ip,
            kind: mission_kind.unwrap_or(kind),
        }
    }

    pub(super) fn run(mut self) -> LanPlan {
        self.generate_main_router();
        self.run_post_generation();

        LanPlan {
            kind: self.kind,
            devices: self.devices,
            forwards: self.forward_table.into_iter().skip(1).collect(),
            mission: self.placement,
        }
    }
}

impl Planner<'_> {
    /// `rng.Next(min, max)`: returns `min <= value < max`.
    pub(crate) fn draw_range(&mut self, min: u32, max: u32) -> u32 {
        if max <= min {
            min
        } else {
            self.rng.draw_in_range(min, max - 1)
        }
    }
}
