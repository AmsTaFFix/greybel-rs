use greyhack_behaviour::{DeviceKind, LOCAL_RANGES, NetworkKind, ROUTER_PORT};

use super::Planner;
use super::addresses::{advance_address, format_address, parse};
use super::post_generation::create_rule;
use crate::generation::lan::DevicePlan;
use crate::generation::network;

impl Planner<'_> {
    pub(super) fn generate_main_router(&mut self) {
        let table = self.kind.public_services();

        self.public_services = self.draw_services(&table);
        self.devices[0].wifi = Some((String::new(), String::new()));

        let computers = if self.kind == NetworkKind::RentServer {
            1
        } else {
            self.draw_range(1, 4)
        };

        self.generate(0, computers, None, true);
    }

    pub(crate) fn generate(
        &mut self,
        device: usize,
        computers: u32,
        start: Option<[u32; 4]>,
        main: bool,
    ) {
        let min = u32::from(main);
        let mut hubs = self.draw_range(min, 4);
        let mut routers = self.draw_range(min, 2);

        if self.total_devices >= self.max_devices {
            hubs = 0;
            routers = 0;
        }

        self.total_devices += hubs + routers;

        let mut computers = computers;

        if computers == 0 && hubs == 0 && routers == 0 {
            computers = 1;
        }

        self.add_computers(device, computers, hubs == 0 && routers == 0, start);

        for _ in 0..hubs {
            let hub = self.add_hub(device);

            self.devices[device].hubs.push(hub);
        }

        for _ in 0..routers {
            let router = self.add_lan_router(device);

            self.devices[device].routers.push(router);
        }
    }

    pub(crate) fn add_device(&mut self, kind: DeviceKind, parent: usize) -> usize {
        self.devices.push(DevicePlan::new(kind, "", Some(parent)));

        self.devices.len() - 1
    }

    pub(crate) fn add_lan_router(&mut self, parent: usize) -> usize {
        let device = self.add_device(DeviceKind::Router, parent);
        let computers = self.draw_range(0, 4);
        let mut start = None;

        self.cursor = advance_address(self.cursor, 1);

        if !self.pending_gateways.is_empty() {
            let ((holder, index), count) = self.pending_gateways.remove(0);
            let gateway_ip = parse(&self.devices[holder].computers[index].local_ip);

            self.cursor = gateway_ip;
            self.cursor[3] = count + computers + 2;
            self.devices[holder].computers[index].gateway = format_address(self.cursor);
        } else if !self.pending_hub.is_empty() {
            start = Some(self.adopt_hub_computers(device, computers));
        } else {
            self.create_subnet();
        }

        self.devices[device].local_ip = format_address(self.cursor);
        self.last_device = device;
        self.generate(device, computers, start, false);
        self.assign_wifi(device);
        self.add_firewall_rules(device);

        device
    }

    pub(super) fn add_adoption_router(&mut self, parent: usize) -> usize {
        let device = self.add_device(DeviceKind::Router, parent);

        self.adopt_hub_computers(device, 1);

        device
    }

    pub(crate) fn adopt_hub_computers(&mut self, device: usize, skip: u32) -> [u32; 4] {
        self.create_subnet();

        let router_address = self.cursor;
        let mut address = advance_address(router_address, skip);

        self.devices[device].local_ip = format_address(router_address);

        for (holder, index) in std::mem::take(&mut self.pending_hub) {
            address = advance_address(address, 1);

            let previous_ip = std::mem::replace(
                &mut self.devices[holder].computers[index].local_ip,
                format_address(address),
            );

            self.devices[holder].computers[index].gateway = format_address(router_address);

            if !self.router_forward_addresses.contains(&previous_ip) {
                for forward in &mut self.forward_table {
                    if forward.lan_ip == previous_ip {
                        forward.lan_ip = format_address(address);
                    }
                }
            }
        }

        self.assign_wifi(device);

        address
    }

    pub(crate) fn add_hub(&mut self, parent: usize) -> usize {
        let device = self.add_device(DeviceKind::Hub, parent);
        let computers = self.draw_range(0, 4);

        if self.pending_hub.is_empty() && self.devices[self.last_device].is_router() {
            self.create_subnet();

            if self.draw_range(0, 2) == 0 {
                self.devices[device].kind = DeviceKind::Switch;
                self.devices[device].local_ip = format_address(self.cursor);
            } else {
                self.cursor = advance_address(self.cursor, 1);
            }
        }

        self.last_device = device;
        self.generate(device, computers, None, false);
        self.add_firewall_rules(device);

        device
    }

    pub(crate) fn create_subnet(&mut self) {
        let subnet = self.create_subnet_base();

        self.cursor = advance_address(subnet, 1);
    }

    pub(super) fn create_subnet_base(&mut self) -> [u32; 4] {
        let prefix = LOCAL_RANGES[self.draw_range(0, 3) as usize];
        let mut third_octet = self.draw_range(0, 26);

        while self.subnets.contains(&format!("{prefix}.{third_octet}.0")) {
            third_octet += 1;
        }

        let subnet = format!("{prefix}.{third_octet}.0");

        self.subnets.push(subnet.clone());

        parse(&subnet)
    }

    pub(crate) fn assign_wifi(&mut self, device: usize) {
        if self.devices[device].is_router() && self.draw_range(0, 3) == 0 {
            let local_ip = self.devices[device].local_ip.clone();
            let wifi = network::generate_wifi_names(self.world_seed, &[self.public_ip, &local_ip]);

            self.devices[device].wifi = Some(wifi);
        }
    }

    pub(crate) fn add_firewall_rules(&mut self, device: usize) {
        if self.devices[device].is_hub() || self.draw_range(0, 2) != 0 {
            return;
        }

        self.devices[device]
            .firewall
            .push(create_rule(false, None, None, None));
        self.denied_devices.push(device);

        if self.draw_range(0, 2) == 0 {
            let address = self.devices[device].local_ip.clone();

            self.devices[device].firewall.push(create_rule(
                true,
                Some(ROUTER_PORT),
                None,
                Some(address),
            ));
        }
    }
}
