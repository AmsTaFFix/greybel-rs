use std::collections::HashMap;

use greyhack_behaviour::{
    AdminAbsence, AdminArrival, CROWN_QUALIFICATION_DAYS, DDOS_LEADERBOARD_PENALTY_SECONDS,
    RankedCompany, RankedGuild, SECONDS_PER_DAY, add_days, calculate_company_weight,
    calculate_effective_max_invested_companies, calculate_guild_points,
    calculate_leaderboard_points, calculate_next_day, find_crown_leader, max_stocks,
    order_companies, record_admin_absence, resolve_admin_arrival, sort_leaderboard,
};
use greyhack_world_core::{NetworkId, Result};

use crate::{CrownState, Guild, GuildId, GuildService};

impl GuildService {
    pub async fn company_leaderboard_points(&self, network: NetworkId) -> Result<i32> {
        let Some(row) = self.networks.find_network(network).await? else {
            return Ok(0);
        };
        let work = self.company_work_performance(network).await?;
        let price = self.company_share_price(network).await?;

        Ok(calculate_leaderboard_points(
            max_stocks(row.kind),
            price,
            work,
        ))
    }

    pub async fn apply_ddos_leaderboard_penalty(&self, public_ip: &str) -> Result<bool> {
        let Some(router) = self.networks.find_router_at(public_ip).await? else {
            return Ok(false);
        };
        let Some((owner, _)) = self.company_majority_owner(router.network).await? else {
            return Ok(false);
        };

        if self.guilds.guild_by_account(&owner).await?.is_none() {
            return Ok(false);
        }

        let penalty_end = self.world.time_seconds() + DDOS_LEADERBOARD_PENALTY_SECONDS;

        self.guilds
            .set_company_ddos_deadline(router.network, penalty_end)
            .await?;
        self.world
            .world_mut()
            .state_mut::<crate::CrownRankState>()
            .mark_dirty();

        Ok(true)
    }

    pub async fn apply_admin_absence_penalty(&self, network: NetworkId) -> Result<()> {
        let Some((guild, current_absence)) = self.resolve_owner_guild_absence(network).await?
        else {
            return Ok(());
        };
        let today = self.world.time_seconds() / SECONDS_PER_DAY;

        if let Some(record) = record_admin_absence(current_absence, today) {
            self.guilds
                .set_guild_absence(guild.id, network, Some(record))
                .await?;
            self.world
                .world_mut()
                .state_mut::<crate::CrownRankState>()
                .mark_dirty();
        }

        Ok(())
    }

    pub async fn mark_company_admin_arrival(&self, network: NetworkId) -> Result<()> {
        let Some((guild, current_absence)) = self.resolve_owner_guild_absence(network).await?
        else {
            return Ok(());
        };
        let today = self.world.time_seconds() / SECONDS_PER_DAY;

        match resolve_admin_arrival(current_absence, today) {
            AdminArrival::Same => {}
            AdminArrival::Remove => {
                self.guilds
                    .set_guild_absence(guild.id, network, None)
                    .await?;
                self.world
                    .world_mut()
                    .state_mut::<crate::CrownRankState>()
                    .mark_dirty();
            }
            AdminArrival::Recover(record) => {
                self.guilds
                    .set_guild_absence(guild.id, network, Some(record))
                    .await?;
                self.world
                    .world_mut()
                    .state_mut::<crate::CrownRankState>()
                    .mark_dirty();
            }
        }

        Ok(())
    }

    pub async fn compute_guild_leaderboard(&self) -> Result<Vec<RankedGuild>> {
        let today = self.world.time_seconds() / SECONDS_PER_DAY;
        let guilds = self.guilds.guilds().await?;
        let mut companies: HashMap<GuildId, Vec<(f64, String, RankedCompany)>> = HashMap::new();

        for network in self.guilds.shared_companies().await? {
            let Some((owner, percent)) = self.company_majority_owner(network).await? else {
                continue;
            };
            let Some(guild) = guilds.iter().find(|guild| guild.bank_account == owner) else {
                continue;
            };
            let points = self.company_leaderboard_points(network).await?;
            let absence = self.guilds.guild_absence(guild.id, network).await?;
            let has_ddos_penalty =
                self.guilds.company_ddos_deadline(network).await? > self.world.time_seconds();
            let name = self.company_name(network).await?;

            companies.entry(guild.id).or_default().push((
                calculate_company_weight(points, percent),
                name,
                RankedCompany {
                    points,
                    owner_percent: percent,
                    ddos_penalty: has_ddos_penalty,
                    admin_penalty_percent: absence.map_or(0, |record| record.percent_on(today)),
                },
            ));
        }

        let mut leaderboard = Vec::new();

        for guild in &guilds {
            let Some(guild_companies) = companies.remove(&guild.id) else {
                continue;
            };

            let guild_companies = order_companies(guild_companies);
            let max =
                calculate_effective_max_invested_companies(guild.investment_perks, guild.total_exp);

            leaderboard.push(RankedGuild {
                name: guild.name.clone(),
                total_points: calculate_guild_points(&guild_companies, max),
            });
        }

        sort_leaderboard(&mut leaderboard);

        Ok(leaderboard)
    }

    pub async fn update_crown_leaderboard(&self) -> Result<()> {
        let now = self.world.time_seconds();

        if !self
            .world
            .world_mut()
            .state_mut::<crate::CrownRankState>()
            .needs_evaluation(now)
        {
            return Ok(());
        }

        self.evaluate_crown_leaderboard(now).await
    }
}

impl GuildService {
    pub async fn resolve_owner_guild_absence(
        &self,
        network: NetworkId,
    ) -> Result<Option<(Guild, Option<AdminAbsence>)>> {
        let Some((owner, _)) = self.company_majority_owner(network).await? else {
            return Ok(None);
        };
        let Some(guild) = self.guilds.guild_by_account(&owner).await? else {
            return Ok(None);
        };
        let absence = self.guilds.guild_absence(guild.id, network).await?;

        Ok(Some((guild, absence)))
    }

    pub async fn evaluate_crown_leaderboard(&self, now: u64) -> Result<()> {
        let leaderboard = self.compute_guild_leaderboard().await?;
        let leader = find_crown_leader(&leaderboard).map(|guild| guild.name.clone());
        let guilds = self.guilds.guilds().await?;
        let mut state = self.guilds.crown_state().await?;
        let mut has_change = false;
        let mut shield_guild = String::new();

        for guild in &guilds {
            if guild.has_crown && leader.as_deref() != Some(guild.name.as_str()) {
                self.guilds.set_guild_crown(guild.id, false).await?;

                if !guild.crown_shield_public_ip.is_empty() {
                    self.guilds.set_guild_shield(guild.id, "").await?;
                    shield_guild.clone_from(&guild.name);
                }

                has_change = true;
            }
        }

        let mut has_leader_crown = false;

        match leader
            .as_deref()
            .and_then(|name| guilds.iter().find(|guild| guild.name == name))
        {
            None => {
                if !state.candidate.is_empty() || state.candidacy_start != 0 {
                    state = CrownState::default();
                    has_change = true;
                }
            }
            Some(guild) => {
                has_leader_crown = guild.has_crown;

                if !guild.has_crown {
                    if state.candidate != guild.name {
                        state = CrownState {
                            candidate: guild.name.clone(),
                            candidacy_start: now,
                        };
                        has_change = true;
                    } else if now.saturating_sub(state.candidacy_start)
                        >= CROWN_QUALIFICATION_DAYS * SECONDS_PER_DAY
                    {
                        self.guilds.set_guild_crown(guild.id, true).await?;
                        has_leader_crown = true;
                        has_change = true;
                    }
                }
            }
        }

        if has_change {
            if !shield_guild.is_empty() {
                self.guilds
                    .delete_crown_shield_network(&shield_guild)
                    .await?;
            }

            self.guilds.set_crown_state(&state).await?;
            self.world
                .world_mut()
                .state_mut::<crate::CrownRankState>()
                .mark_dirty();
        }

        let crown_day = (leader.is_some() && !has_leader_crown)
            .then(|| add_days(state.candidacy_start, CROWN_QUALIFICATION_DAYS));

        self.world
            .world_mut()
            .state_mut::<crate::CrownRankState>()
            .schedule(calculate_next_day(now), crown_day);

        Ok(())
    }
}
