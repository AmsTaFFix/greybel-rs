use greyhack_world_assets::GameTextTable;
use greyhack_world_core::Result;
use mono_random::Random;

use crate::generation::npc_mail::{self, Administrator, Colleague, Owner};
use crate::{Mail, Npc};

/// Grey Hack `NpcInfo`.
fn create_colleague(npc: &Npc, surname: &str, name: &str, mail: String) -> Colleague {
    Colleague {
        surname: surname.to_owned(),
        first_name: name
            .strip_suffix(&format!(" {surname}"))
            .unwrap_or(name)
            .to_owned(),
        address: mail,
        job_role: npc.job_role,
        work_performance: npc.work_performance,
    }
}

impl Mail {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Persona.GenerateMailZeroDay initializes System.Random with a C# int seed"
    )]
    pub async fn generate_npc_mail(&self, address: &str) -> Result<()> {
        if self.rows.has_npc_contents(address).await? {
            return Ok(());
        }

        let Some(person) = self.rows.mail_owner(address).await? else {
            return Ok(());
        };
        let Some(npc) = self.npcs.npc(person).await? else {
            return Ok(());
        };
        let Some(computer) = self.computers.find_computer(npc.computer).await? else {
            return Ok(());
        };

        // Grey Hack `Persona.GenerateMailsContents` ignores player-spawned networks.
        if self
            .networks
            .topology
            .find_computer(self.world.player())
            .await?
            .is_some_and(|player| player.network == computer.network)
        {
            return Ok(());
        }

        let mut network = Vec::new();

        for colleague in self.npcs.npcs_in(computer.network).await? {
            if let Some(row) = self.computers.find_person(colleague.person).await?
                && let Some(mail) = self.rows.mail_address(colleague.person).await?
            {
                network.push(create_colleague(&colleague, &row.surname, &row.name, mail));
            }
        }

        let Some(owner_colleague) = network
            .iter()
            .find(|colleague| colleague.address == address)
        else {
            return Ok(());
        };
        let owner = Owner {
            colleague: owner_colleague.clone(),
            break_start: npc.schedule.break_start(),
            company_align: npc.company_align,
            day_zero_contact: npc.day_zero_contact.clone(),
        };
        let administrator = match (
            self.network_admins.network_admin(computer.network).await?,
            self.network_admins
                .network_admin_person(computer.network)
                .await?,
        ) {
            (Some(stats), Some(person)) => {
                self.computers
                    .find_person(person)
                    .await?
                    .map(|person| Administrator {
                        surname: person.surname,
                        stats,
                    })
            }
            _ => None,
        };
        let mission_contact = self.networks.find_mission_contact(computer.network).await?;
        let texts = GameTextTable::english();
        let resolve_text = |key: &str| texts.get(key).unwrap_or(key).to_owned();
        // The game seeds this generator with `Guid.NewGuid().GetHashCode()`.
        let seed = self.world.world_mut().rng.fork("npc-mail").next_u64() as i32;
        let mut random = Random::new(seed);

        for delivery in npc_mail::generate_mail_contents(
            &mut random,
            &owner,
            &network,
            administrator.as_ref(),
            mission_contact.as_deref(),
            &resolve_text,
        ) {
            if self.rows.mail_account(&delivery.to).await?.is_none() {
                continue;
            }

            let body = if delivery.is_outbound {
                format!("> {}", delivery.text)
            } else {
                delivery.text
            };

            self.rows
                .insert_email(
                    &delivery.to,
                    &delivery.counterparty_address,
                    &delivery.subject,
                    &body,
                )
                .await?;
        }

        self.rows.set_npc_contents(address, true).await
    }
}
