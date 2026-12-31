use greyhack_behaviour::{DeviceKind, NetworkKind, ServiceId, is_same_subnet};

use super::Planner;
use super::addresses::{advance_address, format_address, parse};
use super::services::{is_main_service, is_repeatable};
use crate::ForwardLayout;
use crate::generation::lan::{ComputerPlan, Pool, PoolService, ServicePlan};

impl Planner<'_> {
    pub(super) fn add_computers(
        &mut self,
        device: usize,
        count: u32,
        servers_only: bool,
        start: Option<[u32; 4]>,
    ) {
        let mut pool = Pool::Public;
        let has_private_subnet = !servers_only
            && self.devices[device].is_hub()
            && count > 1
            && self.draw_range(0, 4) < 1;

        if has_private_subnet {
            let address = advance_address(self.create_subnet_base(), 1);
            let gateway = format_address(address);

            self.devices[device].private_gateway.clone_from(&gateway);
            self.devices[device].computers.push(ComputerPlan {
                kind: DeviceKind::Computer,
                local_ip: gateway,
                gateway: greyhack_behaviour::NO_ADDRESS.to_owned(),
                services: Vec::new(),
            });
            self.cursor = address;

            let index = self.devices[device].computers.len() - 1;

            self.pending_gateways.push(((device, index), count));
        }

        if servers_only {
            self.public_services
                .retain(|entry| !is_repeatable(entry.service, self.kind));
        }

        let mut server_count = 0;
        let mut address = start.unwrap_or(self.cursor);

        for _ in 0..count {
            if !servers_only && self.pool(pool).is_empty() {
                pool = Pool::Private;
            }

            address = advance_address(address, 1);

            if start.is_none() {
                self.cursor = address;
            }

            if self.pool(pool).is_empty()
                || (!servers_only && (server_count >= 3 || self.draw_range(0, 100) >= 80))
            {
                self.add_device_computer(device, address);
                continue;
            }

            server_count += 1;
            self.plan_server(device, address, pool, servers_only, has_private_subnet);
        }
    }

    pub(crate) fn plan_server(
        &mut self,
        device: usize,
        address: [u32; 4],
        pool: Pool,
        all_services: bool,
        has_private_subnet: bool,
    ) {
        let available_count =
            u32::try_from(self.pool(pool).len()).expect("value fits the target integer type");
        let mut count = if all_services {
            available_count + 1
        } else {
            self.draw_range(1, available_count + 1)
        };
        let is_router = self.devices[device].is_router();

        if self.kind == NetworkKind::HackShop
            && is_router
            && self
                .pool(pool)
                .iter()
                .any(|entry| entry.service == ServiceId::Repository)
            && count == 1
        {
            count += 1;
        }

        let mut forward_ports = is_router && self.draw_range(0, 4) > 1;
        let mut choice: Vec<PoolService> = Vec::new();
        let mut dropped_services: Vec<PoolService> = Vec::new();

        for _ in 0..count {
            let len =
                u32::try_from(self.pool(pool).len()).expect("value fits the target integer type");

            if len == 0 {
                break;
            }

            let index = self.draw_range(0, len) as usize;
            let entry = self.pool(pool)[index];

            if choice.contains(&entry) {
                continue;
            }

            choice.push(entry);

            if is_repeatable(entry.service, self.kind) {
                if self.draw_range(0, 24) == 0 {
                    self.pool(pool).retain(|other| *other != entry);
                }

                continue;
            }

            if is_main_service(entry.service, self.kind) {
                if !is_router {
                    let restored_services = std::mem::take(&mut dropped_services);

                    self.pool(pool).extend(restored_services);
                    choice.clear();
                    self.add_plain_computer(device, address);
                    break;
                }

                forward_ports = true;
            }

            self.pool(pool).retain(|other| *other != entry);
            dropped_services.push(entry);
        }

        if !choice.is_empty() {
            self.add_server(
                device,
                address,
                DeviceKind::Computer,
                &choice,
                forward_ports && !has_private_subnet,
            );
        }
    }

    pub(crate) fn add_device_computer(&mut self, device: usize, address: [u32; 4]) {
        let kind = self.device_draw.draw(self.rng, self.kind);

        let services: &[ServiceId] = match kind {
            DeviceKind::Camera => &[ServiceId::Http, ServiceId::Cam],
            DeviceKind::Fridge | DeviceKind::Microwave => &[ServiceId::SmartAppliance],
            _ => {
                self.add_plain_computer(device, address);

                return;
            }
        };
        let services: Vec<PoolService> = services
            .iter()
            .map(|service| PoolService {
                service: *service,
                chance: 0,
                closed: false,
            })
            .collect();

        if kind == DeviceKind::Camera {
            self.add_camera(device, address);

            return;
        }

        self.add_server(device, address, kind, &services, false);
    }

    pub(super) fn add_camera(&mut self, device: usize, address: [u32; 4]) {
        let services: Vec<PoolService> = [ServiceId::Http, ServiceId::Cam]
            .into_iter()
            .map(|service| PoolService {
                service,
                chance: 0,
                closed: false,
            })
            .collect();

        self.device_draw.add_camera();
        self.add_server(device, address, DeviceKind::Camera, &services, false);
    }

    pub(super) fn has_smart_appliance(&self) -> bool {
        self.devices.iter().any(|device| {
            device
                .computers
                .iter()
                .any(|computer| matches!(computer.kind, DeviceKind::Fridge | DeviceKind::Microwave))
        })
    }

    pub(super) fn next_ip(&self, gateway: &str) -> [u32; 4] {
        let mut highest = parse(gateway);

        for device in &self.devices {
            let addresses = device
                .computers
                .iter()
                .filter(|computer| computer.gateway == gateway)
                .map(|computer| computer.local_ip.as_str())
                .chain(
                    (!device.local_ip.is_empty()
                        && device.local_ip != gateway
                        && is_same_subnet(&device.local_ip, gateway))
                    .then_some(device.local_ip.as_str()),
                );

            for address in addresses {
                let address = parse(address);

                if address[3] > highest[3] && address[..3] == highest[..3] {
                    highest = address;
                }
            }
        }

        advance_address(highest, 1)
    }

    pub(crate) fn add_plain_computer(&mut self, device: usize, address: [u32; 4]) {
        self.attach(
            device,
            ComputerPlan {
                kind: DeviceKind::Computer,
                local_ip: format_address(address),
                gateway: String::new(),
                services: Vec::new(),
            },
        );
    }

    pub(crate) fn add_server(
        &mut self,
        device: usize,
        address: [u32; 4],
        kind: DeviceKind,
        services: &[PoolService],
        forward_ports: bool,
    ) {
        let lan_ip = format_address(address);
        let mut server_services: Vec<ServicePlan> = Vec::new();

        for entry in services {
            let mut port = entry.service.default_port();

            while server_services.iter().any(|other| other.port == port) {
                port += 1;
            }

            server_services.push(ServicePlan {
                service: entry.service,
                port,
                closed: entry.closed,
            });

            if forward_ports {
                let number = self.allocate_external_port(port, entry.service);

                self.forward_table.push(ForwardLayout {
                    number,
                    lan_ip: lan_ip.clone(),
                    port,
                });

                if !self.devices[device].is_hub() {
                    self.router_forward_addresses.push(lan_ip.clone());
                }
            }
        }

        self.attach(
            device,
            ComputerPlan {
                kind,
                local_ip: lan_ip,
                gateway: String::new(),
                services: server_services,
            },
        );
    }

    pub(super) fn allocate_external_port(&mut self, port: u16, service: ServiceId) -> u16 {
        let next_port = |table: &[ForwardLayout], from: u16| {
            let mut number = from;

            while table.iter().any(|forward| forward.number == number) {
                number = number.wrapping_add(1);
            }

            number
        };
        let number = next_port(&self.forward_table, port);

        if number != port
            && !matches!(
                service,
                ServiceId::Students | ServiceId::Criminals | ServiceId::Employees
            )
        {
            let random = u16::try_from(self.draw_range(1024, 65501))
                .expect("value fits the target integer type");

            return next_port(&self.forward_table, random);
        }

        number
    }

    pub(super) fn attach(&mut self, device: usize, mut computer: ComputerPlan) {
        let holder = &self.devices[device];

        if !holder.private_gateway.is_empty() {
            computer.gateway.clone_from(&holder.private_gateway);
        } else if holder.is_router() || holder.is_switch() {
            computer.gateway.clone_from(&holder.local_ip);
        }

        let has_pending_gateway = computer.gateway.is_empty() && holder.is_hub();

        self.devices[device].computers.push(computer);

        if has_pending_gateway {
            let index = self.devices[device].computers.len() - 1;

            self.pending_hub.push((device, index));
        }
    }
}
