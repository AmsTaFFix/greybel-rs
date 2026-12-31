//! Reachability follows gateways; firewall paths follow the device tree.

mod entry;
mod node;
mod node_id;
mod port;

use entry::Entry;
use node::rank;
pub use node::{LanNode, is_device};
pub use node_id::LanNodeId;
pub use port::LanPort;

use crate::{DeviceKind, is_lan_ip, is_same_subnet, is_valid_ip};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanFailure {
    Unreachable,
    Firewall,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lan<K> {
    entries: Vec<Entry<K>>,
}

impl<K> Lan<K> {
    #[must_use]
    pub fn new(router: LanNode<K>) -> Self {
        Self {
            entries: vec![Entry {
                node: router,
                parent: None,
                children: Vec::new(),
            }],
        }
    }

    #[must_use]
    pub const fn root(&self) -> LanNodeId {
        LanNodeId(0)
    }

    pub fn add(&mut self, parent: LanNodeId, node: LanNode<K>) -> LanNodeId {
        let id = LanNodeId(self.entries.len());
        let node_rank = rank(node.kind);

        self.entries.push(Entry {
            node,
            parent: Some(parent),
            children: Vec::new(),
        });

        let at = self.entries[parent.0]
            .children
            .iter()
            .position(|child| rank(self.entries[child.0].node.kind) > node_rank)
            .unwrap_or(self.entries[parent.0].children.len());

        self.entries[parent.0].children.insert(at, id);

        id
    }

    #[must_use]
    pub fn node(&self, id: LanNodeId) -> &LanNode<K> {
        &self.entries[id.0].node
    }

    pub fn node_mut(&mut self, id: LanNodeId) -> &mut LanNode<K> {
        &mut self.entries[id.0].node
    }

    #[must_use]
    pub fn parent(&self, id: LanNodeId) -> Option<LanNodeId> {
        self.entries[id.0].parent
    }

    #[must_use]
    pub fn children(&self, id: LanNodeId) -> &[LanNodeId] {
        &self.entries[id.0].children
    }

    pub fn nodes(&self) -> impl Iterator<Item = (LanNodeId, &LanNode<K>)> {
        self.entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (LanNodeId(index), &entry.node))
    }

    #[must_use]
    pub fn search_order(&self) -> Vec<LanNodeId> {
        let mut order = Vec::with_capacity(self.entries.len());
        let mut stack = vec![self.root()];

        while let Some(id) = stack.pop() {
            order.push(id);
            stack.extend(self.children(id).iter().rev());
        }

        order
    }

    fn devices(&self, id: LanNodeId) -> impl Iterator<Item = LanNodeId> + '_ {
        self.children(id)
            .iter()
            .copied()
            .filter(|child| self.node(*child).is_device())
    }

    #[must_use]
    pub fn find(&self, address: &str) -> Option<LanNodeId> {
        if address.is_empty() {
            return None;
        }

        self.search_order()
            .into_iter()
            .find(|id| self.node(*id).local_ip == address)
    }

    #[must_use]
    pub fn gateway(&self, id: LanNodeId) -> &str {
        let node = self.node(id);

        if node.is_device() {
            &node.local_ip
        } else {
            &node.gateway
        }
    }

    fn resolve_device(&self, id: LanNodeId) -> LanNodeId {
        if self.node(id).is_device() {
            id
        } else {
            self.parent(id).unwrap_or(id)
        }
    }

    /// Public addresses always respond; existence must be checked separately.
    #[must_use]
    pub fn ping(&self, from: &str, address: &str) -> bool {
        if !is_valid_ip(address) || !is_valid_ip(from) {
            return false;
        }

        if from == address || !is_lan_ip(address) {
            return true;
        }

        let Some(mut target) = self.find(address) else {
            return false;
        };
        let mut computer = false;

        if !self.node(target).is_device() {
            if self.node(target).hidden {
                return false;
            }

            computer = true;

            let Some(gateway) = self.find(self.gateway(target)) else {
                return false;
            };

            target = gateway;
        }

        if self.find(from).is_none() {
            return false;
        }

        let node = self.node(target);

        if !node.is_device() || (node.kind == DeviceKind::Switch && computer) {
            return is_same_subnet(from, address);
        }

        true
    }

    #[must_use]
    pub fn collect_computer_addresses(
        &self,
        gateway: &str,
        same_subnet_devices: bool,
        visible_only: bool,
    ) -> Vec<String> {
        let mut addresses = Vec::new();

        self.collect_computers(
            self.root(),
            gateway,
            same_subnet_devices,
            visible_only,
            &mut addresses,
        );

        addresses
    }

    fn collect_computers(
        &self,
        device: LanNodeId,
        gateway: &str,
        same_subnet_devices: bool,
        visible_only: bool,
        addresses: &mut Vec<String>,
    ) {
        for child in self.children(device) {
            let node = self.node(*child);

            if !node.is_device() && node.gateway == gateway && !(visible_only && node.hidden) {
                addresses.push(node.local_ip.clone());
            }
        }

        let own = &self.node(device).local_ip;

        if same_subnet_devices && own != gateway && is_same_subnet(own, gateway) {
            addresses.push(own.clone());
        }

        for child in self.devices(device).collect::<Vec<_>>() {
            self.collect_computers(child, gateway, same_subnet_devices, visible_only, addresses);
        }
    }

    #[must_use]
    pub fn collect_device_addresses(&self, from: &str) -> Vec<String> {
        self.search_order()
            .into_iter()
            .map(|id| self.node(id))
            .filter(|node| node.is_device() && self.ping(from, &node.local_ip))
            .map(|node| node.local_ip.clone())
            .collect()
    }

    #[must_use]
    pub fn collect_router_lan_addresses(&self, router_ip: &str, visible_only: bool) -> Vec<String> {
        let mut addresses = self.collect_computer_addresses(router_ip, false, visible_only);

        addresses.extend(self.collect_device_addresses(router_ip));

        addresses
    }

    #[must_use]
    pub fn port_table(&self, destination: &str) -> Option<LanNodeId> {
        if !is_lan_ip(destination) || destination == self.node(self.root()).local_ip {
            return Some(self.root());
        }

        self.find(destination)
            .filter(|id| self.node(*id).is_device())
    }

    #[must_use]
    pub fn resolve_local_addresses(
        &self,
        source: &str,
        destination: &str,
        port: u16,
    ) -> (String, String) {
        let source = if is_lan_ip(source) {
            source.to_owned()
        } else {
            self.node(self.root()).local_ip.clone()
        };
        let destination = self
            .port_table(destination)
            .and_then(|router| {
                self.node(router)
                    .ports
                    .iter()
                    .find(|table_port| table_port.number == port)
            })
            .map_or_else(|| destination.to_owned(), |port| port.lan_ip.clone());

        (source, destination)
    }

    #[must_use]
    pub fn find_path(&self, origin: LanNodeId, destination: &str) -> Vec<LanNodeId> {
        let mut path = Vec::new();
        let mut device = self.resolve_device(origin);

        if self.search_path(device, destination, None, &mut path) {
            return path;
        }

        while let Some(parent) = self.parent(device) {
            if self.search_path(parent, destination, Some(device), &mut path) {
                break;
            }

            device = parent;
        }

        path
    }

    fn search_path(
        &self,
        device: LanNodeId,
        destination: &str,
        skip: Option<LanNodeId>,
        path: &mut Vec<LanNodeId>,
    ) -> bool {
        let has_destination = self.node(device).local_ip == destination
            || self.children(device).iter().any(|child| {
                let child = self.node(*child);

                !child.is_device() && child.local_ip == destination
            });

        if has_destination {
            path.push(device);

            return true;
        }

        for child in self.devices(device).collect::<Vec<_>>() {
            if Some(child) != skip && self.search_path(child, destination, None, path) {
                path.push(device);

                return true;
            }
        }

        false
    }

    #[must_use]
    pub fn firewall_ping_status(
        &self,
        source: &str,
        destination: &str,
        port: u16,
    ) -> Option<LanFailure> {
        let (entry, destination) = self.resolve_local_addresses(source, destination, port);

        if !self.ping(&entry, &destination) {
            return Some(LanFailure::Unreachable);
        }

        if self.blocks(source, &entry, port, &destination) {
            return Some(LanFailure::Firewall);
        }

        None
    }

    #[must_use]
    pub fn blocks(&self, source: &str, entry: &str, port: u16, destination: &str) -> bool {
        let Some(entry) = self.find(entry) else {
            return false;
        };

        self.find_path(entry, destination)
            .into_iter()
            .any(|device| {
                let rules = &self.node(device).firewall;
                let matches = |allow: bool| {
                    rules
                        .iter()
                        .any(|rule| rule.allow == allow && rule.matches(source, port, destination))
                };

                matches(false) && !matches(true)
            })
    }

    #[must_use]
    pub fn find_next_address(&self, gateway: &str) -> String {
        let mut highest = gateway.to_owned();

        for address in self.collect_computer_addresses(gateway, true, false) {
            if is_same_subnet(&highest, &address)
                && parse_last_part(&address) > parse_last_part(&highest)
            {
                highest = address;
            }
        }

        replace_last_part(&highest, parse_last_part(&highest) + 1)
    }

    /// Grey Hack `NetworkLan.GenerateSmartPhone`: past the subnet's last address, the first free one from 1.
    #[must_use]
    pub fn find_phone_address(&self, gateway: &str) -> String {
        let address = self.find_next_address(gateway);

        if is_valid_ip(&address) {
            return address;
        }

        let mut last_part = 1;

        while self.find(&replace_last_part(&address, last_part)).is_some() {
            last_part += 1;
        }

        replace_last_part(&address, last_part)
    }
}

/// Lenient because `IP.NextIP` does not validate the final component.
fn parse_last_part(address: &str) -> u32 {
    address
        .rsplit('.')
        .next()
        .and_then(|part| part.parse().ok())
        .unwrap_or(0)
}

/// Values above 255 are allowed, matching `IP.SetLastRange`.
fn replace_last_part(address: &str, last: u32) -> String {
    match address.rfind('.') {
        Some(at) => format!("{}.{last}", &address[..at]),
        None => address.to_owned(),
    }
}
