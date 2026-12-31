use greyhack_behaviour::{
    ROOT_USER, SAFE_MODE_TERMINAL, SAFE_MODE_TERMINAL_RAM_MB, calculate_reboot_seconds,
    is_system_process,
};

use crate::systems::ProcessService;
use crate::systems::computer::failure::ComputerFailure;
use crate::world::RebootEvent;
use crate::{ComputerId, Process, Result};

impl ProcessService {
    /// Player-protected `kernel_task` and `Xorg` survive (`Computer.Reboot`, `PlayerComputer.RemoveAllProcess`).
    pub async fn reboot_computer(&self, computer: ComputerId, until: u64) -> Result<()> {
        let Some(mut row) = self.computer_rows.find_computer(computer).await? else {
            return Ok(());
        };

        let system_processes = if self.world.is_player(computer) {
            self.computer_rows
                .list_processes(computer)
                .await?
                .into_iter()
                .filter(|process| process.system && is_system_process(&process.name))
                .collect()
        } else {
            Vec::new()
        };

        self.world.world_mut().process_ends.insert(computer);
        self.computer_rows.clear_processes(computer).await?;

        for process in system_processes {
            self.computer_rows
                .insert_process(computer, &process)
                .await?;
        }

        row = self
            .computer_rows
            .find_computer(computer)
            .await?
            .unwrap_or(row);
        row.reboot_end = until;

        self.computer_rows.save_computer(&row).await
    }

    /// Grey Hack `ConfigOS.Reboot`.
    pub async fn reboot(&self, computer: ComputerId, flood_mode: bool) -> Result<bool> {
        let until = self.world.time_seconds() + calculate_reboot_seconds(flood_mode);

        if !self.computer_rows.has_computer(computer).await? {
            return Ok(false);
        }

        self.reboot_computer(computer, until).await?;
        self.world.events().publish(RebootEvent { computer });

        Ok(true)
    }

    /// Grey Hack `PlayerComputer.Reboot`; safe mode starts `Terminal-safemode` instead of the desktop.
    pub async fn reboot_player(&self, safe_mode: bool) -> Result<bool> {
        let player = self.world.player();

        if !self.reboot(player, false).await? {
            return Ok(false);
        }

        if safe_mode || !self.startup.list_startup_failures(player).await?.is_empty() {
            self.computer_rows
                .spawn_process_as(
                    player,
                    &Process {
                        pid: 0,
                        user: ROOT_USER.to_owned(),
                        name: SAFE_MODE_TERMINAL.to_owned(),
                        cpu: 0.0,
                        ram_mb: SAFE_MODE_TERMINAL_RAM_MB,
                        system: true,
                        service: None,
                        is_terminal: true,
                    },
                )
                .await?;
        } else if self
            .net_cards
            .find_active_net_card(player)
            .await?
            .is_some_and(|card| card.wifi)
        {
            // Refusal is reported to the client's network window; the computer stays put.
            let _ = self.net_cards.auto_connect_wifi().await?;
        }

        Ok(true)
    }

    /// Root account or root-group membership (`ConfigOS`).
    async fn has_root_rights(&self, computer: ComputerId, user: &str) -> Result<bool> {
        Ok(self
            .users
            .find_user(computer, user)
            .await?
            .is_some_and(|user| {
                user.is_root() || user.groups.iter().any(|group| group == ROOT_USER)
            }))
    }

    /// Grey Hack `ComputerIntrinsics.reboot`, `Terminal.RebootingSystem`.
    pub async fn reboot_as(
        &self,
        computer: ComputerId,
        user: &str,
        terminal_computers: &[ComputerId],
        safe_mode: bool,
    ) -> Result<Result<bool, ComputerFailure>> {
        if !self.has_root_rights(computer, user).await? {
            return Ok(Err(ComputerFailure::NoRebootPermission));
        }

        if computer != self.world.player() && safe_mode {
            return Ok(Err(ComputerFailure::RemoteSafeMode));
        }

        let player = self.world.player();
        let at_player = computer == player
            && terminal_computers
                .last()
                .is_none_or(|computer| *computer == player);

        Ok(Ok(if at_player {
            self.reboot_player(safe_mode).await?
        } else {
            self.reboot(computer, false).await?
        }))
    }
}
