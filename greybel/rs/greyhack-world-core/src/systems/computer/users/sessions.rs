use greyhack_behaviour::{GUEST_USER, ROOT_USER, is_system_process};

use crate::systems::UserService;
use crate::{ComputerId, NpcLookup, Result};

impl UserService {
    pub async fn list_sessions(&self, computer: ComputerId) -> Result<Vec<String>> {
        self.computer_rows.list_sessions(computer).await
    }

    pub async fn open_session(&self, computer: ComputerId, user: &str) -> Result<()> {
        self.computer_rows.insert_session(computer, user).await
    }

    /// Admin counts as active root on non-player networks (`Computer.GetAdmin`, `Persona.IsLogged`).
    async fn is_admin_active(&self, computer: ComputerId) -> Result<bool> {
        let Some(row) = self.computer_rows.find_computer(computer).await? else {
            return Ok(false);
        };

        if row.network_kind.is_player_network() {
            return Ok(false);
        }

        let Some(person) = self
            .network_admins
            .find_network_admin_person(&self.world, row.network)
            .await?
        else {
            return Ok(false);
        };

        let state = self
            .npcs
            .find_npc_state(&self.world, NpcLookup::Person(person))
            .await?;

        Ok(state.is_some_and(|admin| admin.online && !admin.dead_or_fired))
    }

    /// Grey Hack `Computer.IsAnyActiveUser`.
    pub async fn has_active_users(&self, computer: ComputerId) -> Result<bool> {
        Ok(self.is_admin_active(computer).await?
            || !self.computer_rows.list_sessions(computer).await?.is_empty()
            || self
                .computer_rows
                .list_processes(computer)
                .await?
                .iter()
                .any(|process| !is_system_process(&process.name)))
    }

    /// Grey Hack `Computer.IsRootActiveUser`.
    pub async fn has_active_root_user(&self, computer: ComputerId) -> Result<bool> {
        Ok(self.is_admin_active(computer).await?
            || self
                .computer_rows
                .list_sessions(computer)
                .await?
                .iter()
                .any(|user| user == ROOT_USER)
            || self
                .computer_rows
                .list_processes(computer)
                .await?
                .iter()
                .any(|process| !is_system_process(&process.name) && process.user == ROOT_USER))
    }

    /// Grey Hack `MetaLibIntrinsics`.
    pub async fn is_guest_active(&self, computer: ComputerId) -> Result<bool> {
        Ok(self
            .computer_rows
            .list_processes(computer)
            .await?
            .iter()
            .any(|process| process.user == GUEST_USER))
    }

    pub async fn open_new_session(&self, computer: ComputerId, user: &str) -> Result<bool> {
        if self.find_user(computer, user).await?.is_none()
            || self
                .list_sessions(computer)
                .await?
                .iter()
                .any(|name| name == user)
        {
            return Ok(false);
        }

        self.open_session(computer, user).await?;

        Ok(true)
    }
}
