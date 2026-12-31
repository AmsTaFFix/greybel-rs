use greyhack_behaviour::{DeviceKind, ServiceId, is_same_subnet};
use greyhack_world_missions::{ItemKind, MissionPlacement, assign_computers};

use super::Planner;
use super::addresses::format_address;
use super::post_generation::create_rule;
use crate::ForwardLayout;
use crate::generation::lan::{ComputerPlan, ServicePlan};

impl Planner<'_> {
    pub(crate) fn collect_computers_in_order(&self, device: usize, addresses: &mut Vec<String>) {
        addresses.extend(
            self.devices[device]
                .computers
                .iter()
                .filter(|computer| computer.kind == DeviceKind::Computer)
                .map(|computer| computer.local_ip.clone()),
        );

        for child in self.children(device) {
            self.collect_computers_in_order(child, addresses);
        }
    }

    pub(crate) fn is_reachable_from_router(&self, computer: &str) -> bool {
        let router = &self.devices[0].local_ip;
        let Some(gateway) = self
            .devices
            .iter()
            .flat_map(|device| &device.computers)
            .find(|candidate| candidate.local_ip == computer)
            .map(|candidate| candidate.gateway.as_str())
        else {
            return false;
        };

        if let Some(device) = self
            .devices
            .iter()
            .find(|device| !device.local_ip.is_empty() && device.local_ip == gateway)
        {
            return !device.is_switch() || is_same_subnet(router, computer);
        }

        let has_computer_gateway = self
            .devices
            .iter()
            .flat_map(|device| &device.computers)
            .any(|candidate| !gateway.is_empty() && candidate.local_ip == gateway);

        has_computer_gateway && is_same_subnet(router, computer)
    }

    pub(crate) fn select_mission_computers(
        &mut self,
        count: usize,
        reachable_only: bool,
    ) -> Vec<String> {
        let mut available_computers = Vec::new();

        self.collect_computers_in_order(0, &mut available_computers);

        if reachable_only {
            available_computers.retain(|computer| self.is_reachable_from_router(computer));
        }

        if count <= available_computers.len() {
            return available_computers;
        }

        let router_ip = self.devices[0].local_ip.clone();
        let mut extra_ips = Vec::new();

        for _ in available_computers.len()..count {
            let local_ip = format_address(self.next_ip(&router_ip));

            self.attach(
                0,
                ComputerPlan {
                    kind: DeviceKind::Computer,
                    local_ip: local_ip.clone(),
                    gateway: String::new(),
                    services: Vec::new(),
                },
            );
            extra_ips.push(local_ip);
        }

        if reachable_only {
            available_computers.extend(extra_ips);
        } else {
            available_computers.clear();
            self.collect_computers_in_order(0, &mut available_computers);
        }

        available_computers
    }

    pub(super) fn create_mission(&mut self) {
        let Some(request) = self.mission.take() else {
            return;
        };
        let count = request.part.computers.len();
        let available_computers =
            self.select_mission_computers(count, request.needs_reachable_computers());

        if available_computers.len() < count {
            return;
        }

        let assignments = assign_computers(&request, available_computers, |length| {
            self.draw_range(
                0,
                u32::try_from(length).expect("value fits the target integer type"),
            ) as usize
        });
        let mut websites = Vec::new();

        if request.is_chain() {
            let forward_existing =
                request.kind().is_procedural() || request.needs_reachable_computers();

            for assignment in &assignments {
                for item in &request.part.computers[assignment.computer_index].items {
                    if let ItemKind::Service { service, .. } = &item.kind
                        && let Some(service) = ServiceId::from_code(i64::from(*service))
                        && self.add_mission_service(&assignment.local_ip, service, forward_existing)
                        && service == ServiceId::Http
                    {
                        websites.push((assignment.local_ip.clone(), item.id.clone()));
                    }
                }

                if request.needs_reachable_computers() {
                    self.swap_to_default_port(
                        &assignment.local_ip,
                        &request,
                        assignment.computer_index,
                    );
                }
            }
        }

        let placement = MissionPlacement {
            local_ips: assignments
                .iter()
                .map(|assignment| assignment.local_ip.clone())
                .collect(),
            assignments,
            websites,
            request,
        };

        self.devices[0].firewall.extend(placement.firewall_rules());
        self.placement = Some(placement);
    }

    pub(crate) fn add_mission_service(
        &mut self,
        local_ip: &str,
        service: ServiceId,
        forward_existing: bool,
    ) -> bool {
        let Some((device, computer_index)) =
            self.devices.iter().enumerate().find_map(|(device, plan)| {
                plan.computers
                    .iter()
                    .position(|computer| computer.local_ip == local_ip)
                    .map(|computer_index| (device, computer_index))
            })
        else {
            return false;
        };
        let current_port = self.devices[device].computers[computer_index]
            .services
            .iter()
            .find(|plan| plan.service == service)
            .map(|plan| plan.port);

        let port = match current_port {
            Some(port) => {
                if !forward_existing
                    || self
                        .forward_table
                        .iter()
                        .any(|forward| forward.lan_ip == local_ip && forward.port == port)
                {
                    return false;
                }

                port
            }
            None => {
                let mut port = service.default_port();

                while self.devices[device].computers[computer_index]
                    .services
                    .iter()
                    .any(|other| other.port == port)
                {
                    port += 1;
                }

                self.devices[device].computers[computer_index]
                    .services
                    .push(ServicePlan {
                        service,
                        port,
                        closed: false,
                    });

                port
            }
        };
        let number = self.allocate_external_port(port, service);

        self.forward_table.push(ForwardLayout {
            number,
            lan_ip: local_ip.to_owned(),
            port,
        });

        if !self.devices[device].is_hub() {
            self.router_forward_addresses.push(local_ip.to_owned());
        }

        current_port.is_none()
    }

    pub(crate) fn swap_to_default_port(
        &mut self,
        local_ip: &str,
        request: &greyhack_world_missions::MissionRequest,
        computer: usize,
    ) {
        for item in &request.part.computers[computer].items {
            let ItemKind::Service { service, .. } = &item.kind else {
                continue;
            };
            let Some(service) = ServiceId::from_code(i64::from(*service)) else {
                continue;
            };
            let Some(internal_port) = self
                .devices
                .iter()
                .flat_map(|device| &device.computers)
                .find(|candidate| candidate.local_ip == local_ip)
                .and_then(|candidate| {
                    candidate
                        .services
                        .iter()
                        .find(|plan| plan.service == service)
                        .map(|plan| plan.port)
                })
            else {
                continue;
            };
            let Some(forward_index) = self
                .forward_table
                .iter()
                .position(|forward| forward.lan_ip == local_ip && forward.port == internal_port)
            else {
                continue;
            };
            let target = service.default_port();

            if let Some(other) = self
                .forward_table
                .iter()
                .position(|forward| forward.number == target)
            {
                self.forward_table[other].number = self.forward_table[forward_index].number;
            }

            self.forward_table[forward_index].number = target;
            self.allow_through_firewalls(local_ip);
        }
    }

    pub(super) fn allow_through_firewalls(&mut self, lan_ip: &str) {
        let mut device = self.find_holder(lan_ip);

        while let Some(current) = device {
            if !self.devices[current].firewall.is_empty() {
                self.devices[current].firewall.push(create_rule(
                    true,
                    None,
                    None,
                    Some(lan_ip.to_owned()),
                ));
            }

            device = self.devices[current].parent;
        }
    }
}
