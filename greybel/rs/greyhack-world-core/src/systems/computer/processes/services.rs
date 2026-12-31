use greyhack_behaviour::{ROOT_USER, ServiceId};

use crate::systems::ProcessService;
use crate::{ComputerId, Port, Result};

impl ProcessService {
    pub async fn list_ports(&self, computer: ComputerId) -> Result<Vec<Port>> {
        self.computer_rows.list_ports(computer).await
    }

    pub async fn has_service(&self, computer: ComputerId, id: ServiceId) -> Result<bool> {
        Ok(self
            .computer_rows
            .find_service_port(computer, id)
            .await?
            .is_some())
    }

    pub async fn start_service(
        &self,
        computer: ComputerId,
        id: ServiceId,
        version: &str,
    ) -> Result<bool> {
        if self.has_service(computer, id).await? {
            return Ok(false);
        }

        let library = self
            .library_rows
            .resolve_library_row(id.library_kind(), version)
            .await?;

        self.computer_rows
            .insert_port(
                computer,
                &Port {
                    number: id.default_port(),
                    service: id,
                    version: version.to_owned(),
                    closed: false,
                    visible: true,
                },
                library,
            )
            .await?;
        self.computer_rows
            .spawn_process(computer, ROOT_USER, id.daemon(), Some(id), false)
            .await?;

        Ok(true)
    }

    pub async fn stop_service(&self, computer: ComputerId, id: ServiceId) -> Result<bool> {
        let service_present = self.has_service(computer, id).await?;

        self.computer_rows
            .remove_service_ports(computer, id)
            .await?;
        self.world.world_mut().process_ends.insert(computer);
        self.computer_rows
            .end_service_processes(computer, id)
            .await?;

        Ok(service_present)
    }

    /// 0 when none; the last matching service wins (`ScriptsUtil.GetPuertoServicio`).
    pub async fn find_library_service_port(
        &self,
        computer: ComputerId,
        library_name: &str,
    ) -> Result<u16> {
        Ok(self
            .list_ports(computer)
            .await?
            .into_iter()
            .rev()
            .find(|port| port.service.library() == library_name)
            .map_or(0, |port| port.number))
    }
}
