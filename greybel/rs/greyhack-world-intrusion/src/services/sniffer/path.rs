use greyhack_behaviour::{DeviceKind, is_lan_ip};
use greyhack_world_core::{ComputerId, Result, RouterId};
use greyhack_world_effects::WorkId;

use crate::{SnifferPacket, SnifferService};

impl SnifferService {
    pub async fn start_sniffer(&self, computer: ComputerId) -> Result<Option<WorkId>> {
        let Some(computer) = self.computers.find_computer(computer).await? else {
            return Ok(None);
        };

        Ok(Some(
            self.subscribers
                .insert_sniffer(computer.id, computer.router)
                .await?,
        ))
    }

    pub async fn capture(&self, sniffers: &[WorkId], packet: &SnifferPacket) -> Result<()> {
        for &id in sniffers {
            self.end(id, packet.clone()).await?;
        }

        Ok(())
    }

    pub async fn find_sniffers_on_path(&self, devices: &[ComputerId]) -> Result<Vec<WorkId>> {
        let mut parents = Vec::new();
        let mut roots = Vec::new();

        for &device in devices {
            match self
                .computers
                .find_computer(device)
                .await?
                .and_then(|row| row.router)
            {
                Some(parent) => parents.push(parent),
                None => roots.push(device),
            }
        }

        let mut sniffers = Vec::new();

        for id in self.subscribers.find_sniffers_by_routers(&parents).await? {
            if self
                .subscribers
                .sniffer_computer(id)
                .await?
                .is_some_and(|computer| devices.contains(&computer))
            {
                sniffers.push(id);
            }
        }

        // Sniffers running directly on a router need a separate query: routers have no parent ID.
        for root in roots {
            sniffers.extend(self.subscribers.find_sniffers_by_computer(root).await?);
        }

        sniffers.sort_unstable();
        sniffers.dedup();

        Ok(sniffers)
    }

    pub async fn resolve_login_path(
        &self,
        source: ComputerId,
        destination: ComputerId,
        address: &str,
    ) -> Result<Vec<ComputerId>> {
        let source_path = self.resolve_ancestry(source).await?;
        let is_lan = is_lan_ip(address);
        let mut path_destination = destination;

        // A connection to a router's LAN address stops at that router even if its ports forward elsewhere.
        if is_lan
            && let Some(root) = source_path.last()
            && self
                .computers
                .find_computer(*root)
                .await?
                .is_some_and(|row| row.local_ip == address)
        {
            path_destination = *root;
        }

        let destination_path = self.resolve_ancestry(path_destination).await?;
        let common_ancestor = source_path.iter().find_map(|source| {
            destination_path
                .iter()
                .position(|device| device == source)
                .map(|destination| (*source, destination))
        });
        let mut path = Vec::new();

        if is_lan && let Some((common_ancestor, destination_index)) = common_ancestor {
            let source_index = source_path
                .iter()
                .position(|device| *device == common_ancestor)
                .expect("the common ancestor came from the source path");

            path.extend_from_slice(&source_path[..=source_index]);
            path.extend(destination_path[..destination_index].iter().rev().copied());
        } else {
            path.extend(source_path);
            path.extend(destination_path);
        }

        path.dedup();
        self.add_hub_siblings(source, &mut path).await?;
        self.add_hub_siblings(path_destination, &mut path).await?;

        Ok(path)
    }
}

impl SnifferService {
    pub async fn resolve_ancestry(&self, device: ComputerId) -> Result<Vec<ComputerId>> {
        let mut path = Vec::new();
        let mut current = Some(device);

        while let Some(device) = current {
            if path.contains(&device) {
                break;
            }

            path.push(device);
            current = self
                .computers
                .find_computer(device)
                .await?
                .and_then(|row| row.router)
                .map(RouterId::computer);
        }

        Ok(path)
    }

    pub async fn add_hub_siblings(
        &self,
        endpoint: ComputerId,
        path: &mut Vec<ComputerId>,
    ) -> Result<()> {
        let Some(row) = self.computers.find_computer(endpoint).await? else {
            return Ok(());
        };
        let Some(parent) = row.parent else {
            return Ok(());
        };

        if self
            .computers
            .find_computer(parent)
            .await?
            .is_none_or(|row| row.kind != DeviceKind::Hub)
        {
            return Ok(());
        }

        for peer in self.computers.list_computers_in(row.network).await? {
            if peer.parent == Some(parent) && peer.id != endpoint && !path.contains(&peer.id) {
                path.push(peer.id);
            }
        }

        Ok(())
    }
}
