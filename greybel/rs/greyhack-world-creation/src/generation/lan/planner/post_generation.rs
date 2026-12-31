use greyhack_behaviour::{DeviceKind, FirewallRule, ROUTER_PORT, is_same_subnet};

use super::Planner;
use super::services::is_repeatable;

pub(super) fn create_rule(
    allow: bool,
    port: Option<u16>,
    source: Option<String>,
    destination: Option<String>,
) -> FirewallRule {
    FirewallRule {
        allow,
        port,
        source,
        destination,
    }
}

impl Planner<'_> {
    pub(super) fn run_post_generation(&mut self) {
        if !self.pending_hub.is_empty() && !self.adopt_in_subtree(0) {
            let children = self.children(0);

            if !children.is_empty() {
                let parent = children[self.draw_range(
                    0,
                    u32::try_from(children.len()).expect("value fits the target integer type"),
                ) as usize];
                let router = self.add_adoption_router(parent);

                self.devices[parent].routers.push(router);
            }
        }

        self.place_main_services();

        if self.device_draw.cameras() == 0 && self.has_smart_appliance() {
            let address = self.next_ip(&self.devices[0].local_ip.clone());

            self.add_camera(0, address);
        }

        self.allow_addresses();
        self.create_mission();
        self.allow_main_services();
        self.configure_main_firewall();
    }

    pub(super) fn children(&self, device: usize) -> Vec<usize> {
        let device = &self.devices[device];

        device.hubs.iter().chain(&device.routers).copied().collect()
    }

    pub(crate) fn adopt_in_subtree(&mut self, device: usize) -> bool {
        if self.draw_range(0, 4) == 0 {
            let router = self.add_adoption_router(device);

            self.devices[device].routers.push(router);

            return true;
        }

        for child in self.children(device) {
            if self.adopt_in_subtree(child) {
                return true;
            }
        }

        false
    }

    pub(crate) fn place_main_services(&mut self) {
        self.public_services
            .retain(|entry| !is_repeatable(entry.service, self.kind));

        let children = self.children(0);

        if self.public_services.is_empty() || children.is_empty() {
            return;
        }

        let parent = children[self.draw_range(
            0,
            u32::try_from(children.len()).expect("value fits the target integer type"),
        ) as usize];
        let router = self.add_adoption_router(parent);
        let computers = self.draw_range(1, 5);

        self.add_computers(router, computers, true, None);
        self.devices[parent].routers.push(router);
    }

    pub(crate) fn configure_main_firewall(&mut self) {
        if self.devices[0].firewall.is_empty() {
            return;
        }

        let router_ip = self.devices[0].local_ip.clone();
        let forwards: Vec<(u16, String)> = self
            .forward_table
            .iter()
            .filter(|forward| forward.lan_ip != router_ip)
            .map(|forward| (forward.number, forward.lan_ip.clone()))
            .collect();

        for (number, lan_ip) in forwards {
            self.devices[0]
                .firewall
                .push(create_rule(true, Some(number), None, Some(lan_ip)));
        }
    }

    pub(crate) fn allow_main_services(&mut self) {
        if self.denied_devices.is_empty() {
            return;
        }

        let targets: Vec<String> = self
            .forward_table
            .iter()
            .filter(|forward| forward.number != ROUTER_PORT)
            .map(|forward| forward.lan_ip.clone())
            .collect();

        for lan_ip in targets {
            self.allow_through_firewalls(&lan_ip);
        }
    }

    pub(super) fn find_holder(&self, lan_ip: &str) -> Option<usize> {
        for (index, device) in self.devices.iter().enumerate() {
            if device.local_ip == lan_ip {
                return device.parent;
            }

            if device
                .computers
                .iter()
                .any(|computer| computer.local_ip == lan_ip)
            {
                return Some(index);
            }
        }

        None
    }

    pub(crate) fn allow_addresses(&mut self) {
        for device in self.denied_devices.clone() {
            let count = self.draw_range(1, 5);
            let sources = self.sample_allowed_computers(device, count);

            if sources.is_empty() {
                self.devices[device].firewall.remove(0);
            }

            for source in sources {
                self.devices[device]
                    .firewall
                    .push(create_rule(true, None, Some(source), None));
            }
        }
    }

    pub(crate) fn sample_allowed_computers(&mut self, device: usize, count: u32) -> Vec<String> {
        let own_subnet = self.devices[device].local_ip.clone();
        let mut candidates: Vec<(String, DeviceKind)> = Vec::new();
        let mut child = own_subnet.clone();
        let mut current = self.devices[device].parent;

        while let Some(holder) = current {
            for peer in self.children(holder) {
                let peer = &self.devices[peer];

                if peer.firewall.is_empty() && peer.local_ip != child {
                    candidates.extend(
                        peer.computers
                            .iter()
                            .map(|computer| (computer.local_ip.clone(), computer.kind)),
                    );
                }
            }

            if !self.devices[holder].firewall.is_empty() {
                break;
            }

            candidates.extend(
                self.devices[holder]
                    .computers
                    .iter()
                    .map(|computer| (computer.local_ip.clone(), computer.kind)),
            );
            child.clone_from(&self.devices[holder].local_ip);
            current = self.devices[holder].parent;
        }

        candidates.retain(|(address, kind)| {
            !is_same_subnet(address, &own_subnet) && *kind != DeviceKind::Camera
        });

        let mut sample = Vec::new();

        for _ in 0..count {
            if candidates.is_empty() {
                break;
            }

            let index = self.draw_range(
                0,
                u32::try_from(candidates.len()).expect("value fits the target integer type"),
            ) as usize;

            sample.push(candidates.remove(index).0);
        }

        sample
    }
}
