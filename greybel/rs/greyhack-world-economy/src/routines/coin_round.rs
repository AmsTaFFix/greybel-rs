use std::rc::Rc;

use greyhack_behaviour::{pick_by_power, pick_machine, to_cycle_seconds};
use greyhack_world_core::{CoinId, ComputerService, WorldRef};
use greyhack_world_effects::{
    Result as RoutineResult, Routine, RoutineError, RoutineId, Scheduler, WorkId,
};
use greyhack_world_storage::TableSet;
use greyhack_world_storage::sql::{execute, fetch_value};
use turso::{Connection, params};

use crate::routines::MineJobReport;
use crate::storage::{RoutineRepository, schema};
use crate::{CoinService, MineJobFailure, MineJobService, WalletService};

pub struct CoinRound {
    world: WorldRef,
    computers: greyhack_world_modules::Dep<ComputerService>,
    coins: greyhack_world_modules::Dep<CoinService>,
    wallets: greyhack_world_modules::Dep<WalletService>,
    mine_jobs: greyhack_world_modules::Dep<MineJobService>,
    routines: Rc<RoutineRepository>,
    scheduler: Rc<Scheduler>,
}

pub(crate) struct CoinRoundDependencies {
    pub(crate) computers: greyhack_world_modules::Dep<ComputerService>,
    pub(crate) coins: greyhack_world_modules::Dep<CoinService>,
    pub(crate) wallets: greyhack_world_modules::Dep<WalletService>,
    pub(crate) mine_jobs: greyhack_world_modules::Dep<MineJobService>,
    pub(crate) routines: Rc<RoutineRepository>,
    pub(crate) scheduler: Rc<Scheduler>,
}

impl CoinRound {
    pub(crate) fn new(world: &WorldRef, dependencies: CoinRoundDependencies) -> Self {
        Self {
            world: world.clone(),
            computers: dependencies.computers,
            coins: dependencies.coins,
            wallets: dependencies.wallets,
            mine_jobs: dependencies.mine_jobs,
            routines: dependencies.routines,
            scheduler: dependencies.scheduler,
        }
    }

    pub(crate) async fn schedule(&self, coin: CoinId) -> greyhack_world_core::Result<()> {
        let Some(data) = self.coins.coin(coin).await? else {
            return Ok(());
        };

        if self.routines.coin_round(coin).await?.is_some() {
            return Ok(());
        }

        let at = data
            .last_cycle_at
            .map_or(self.world.time_seconds(), |last| {
                last.saturating_add(to_cycle_seconds(data.cycle_hours))
                    .max(self.world.time_seconds())
            });

        self.schedule_at(at, coin).await?;

        Ok(())
    }

    pub async fn schedule_at(
        &self,
        at: u64,
        coin: CoinId,
    ) -> greyhack_world_core::Result<RoutineId> {
        Ok(self
            .scheduler
            .schedule::<Self>(&self.world.db().connection(), at, &coin)
            .await?)
    }

    async fn execute(&self, coin: CoinId) -> greyhack_world_core::Result<()> {
        let Some(mut data) = self.coins.coin(coin).await? else {
            self.world
                .world_mut()
                .state_mut::<MineJobReport>()
                .errors
                .push(MineJobFailure::MissingCoin);

            let work = self.coin_jobs(coin).await?;

            return self
                .mine_jobs
                .fail(&work, &MineJobFailure::MissingCoin)
                .await;
        };
        let now = self.world.time_seconds();
        let mut candidates = Vec::new();
        let mut unavailable_jobs = Vec::new();

        for job in self.mine_jobs.coin_subscribers(coin).await? {
            if self.computers.has_computer(job.computer).await? {
                // The game selects a wallet by total power, then uniformly among all its machines.
                let power = self
                    .computers
                    .read_hardware(job.computer)
                    .await?
                    .mining_power();

                candidates.push(Candidate {
                    job: job.id,
                    subwallet: job.subwallet,
                    power: f64::from(power),
                });
            } else {
                unavailable_jobs.push(job.id);
            }
        }

        data.last_cycle_at = Some(now);
        self.coins.save_coin(&data).await?;
        if !unavailable_jobs.is_empty() {
            self.world
                .world_mut()
                .state_mut::<MineJobReport>()
                .errors
                .push(MineJobFailure::ComputerUnavailable);
            self.mine_jobs
                .fail(&unavailable_jobs, &MineJobFailure::ComputerUnavailable)
                .await?;
        }

        if let Some(winner) = self.draw_miner(coin, candidates).await? {
            let outcome = match self.coins.mine(coin, &winner.subwallet).await? {
                Ok(()) => Ok(()),
                Err(failure) => {
                    self.world
                        .world_mut()
                        .state_mut::<MineJobReport>()
                        .errors
                        .push(failure.clone());

                    Err(failure)
                }
            };

            self.mine_jobs.end(winner.job, outcome).await?;
        }

        if !self.mine_jobs.coin_subscribers(coin).await?.is_empty() {
            let next = now.saturating_add(to_cycle_seconds(data.cycle_hours));

            self.scheduler
                .schedule::<Self>(&self.world.db().connection(), next, &coin)
                .await?;
        }

        Ok(())
    }

    async fn draw_miner(
        &self,
        coin: CoinId,
        candidates: Vec<Candidate>,
    ) -> greyhack_world_core::Result<Option<Candidate>> {
        let mut wallets: Vec<WalletDraw> = Vec::new();

        for candidate in candidates {
            let owner = self
                .wallets
                .subwallet(coin, &candidate.subwallet)
                .await?
                .map(|subwallet| subwallet.wallet_user)
                .unwrap_or_default();

            match wallets.iter_mut().find(|wallet| wallet.owner == owner) {
                Some(wallet) => {
                    wallet.power += candidate.power;
                    wallet.machines.push(candidate);
                }
                None => wallets.push(WalletDraw {
                    owner,
                    power: candidate.power,
                    machines: vec![candidate],
                }),
            }
        }

        let powers: Vec<f64> = wallets.iter().map(|wallet| wallet.power).collect();
        let Some(choice) = pick_by_power(&mut self.world.world_mut().rng, &powers) else {
            return Ok(None);
        };
        let mut machines = wallets.swap_remove(choice).machines;
        let machine = pick_machine(&mut self.world.world_mut().rng, machines.len());

        Ok(Some(machines.swap_remove(machine)))
    }

    async fn coin_jobs(&self, coin: CoinId) -> greyhack_world_core::Result<Vec<WorkId>> {
        Ok(self
            .mine_jobs
            .coin_subscribers(coin)
            .await?
            .iter()
            .map(|job| job.id)
            .collect())
    }
}

struct Candidate {
    job: WorkId,
    subwallet: String,
    power: f64,
}

struct WalletDraw {
    owner: String,
    machines: Vec<Candidate>,
    power: f64,
}

impl Routine for CoinRound {
    type Data = CoinId;

    const KEY: &'static str = "economy.coin_round";
    const PRIORITY: i64 = 1;

    fn tables() -> TableSet {
        schema::COIN_ROUNDS
    }

    async fn store(&self, conn: &Connection, id: RoutineId, data: &CoinId) -> RoutineResult<()> {
        execute(
            conn,
            "INSERT INTO routine_mining_rounds (routine_id, coin_id) VALUES (?1, ?2)",
            params![id.value().cast_signed(), data.0],
        )
        .await?;

        Ok(())
    }

    async fn load(&self, conn: &Connection, id: RoutineId) -> RoutineResult<Option<CoinId>> {
        let coin = fetch_value::<u32>(
            conn,
            "SELECT coin_id FROM routine_mining_rounds WHERE routine_id = ?1",
            params![id.value().cast_signed()],
        )
        .await?;

        Ok(coin.map(CoinId))
    }

    async fn run(&self, _id: RoutineId, data: CoinId) -> RoutineResult<()> {
        self.execute(data).await.map_err(RoutineError::new)
    }
}
