#![deny(clippy::await_holding_refcell_ref)]

pub mod generation;
pub mod model;
pub mod objects;
pub mod routes;
pub mod routines;
pub mod services;
pub mod storage;

use std::rc::Rc;

pub use generation::{CoinDraft, generate_default_coins};
use greyhack_world_core::WorldRef;
use greyhack_world_effects::Routine;
use greyhack_world_modules::{Module, Registry};
use greyhack_world_storage::DomainSchema;
pub use model::*;
pub use objects::{
    BlockchainHandle, CoinHandle, CoinRef, SubWalletHandle, SubWalletRef, WalletHandle,
};
pub use routines::{
    CoinRound, DailyUpkeep, MineJob, MineJobFailure, MineJobReport, MineJobService, MineJobState,
    Payment,
};
pub use services::{Bank, CoinService, Connectivity, EconomyFailure, Market, WalletService};
use storage::{
    BankRepository, CoinRepository, MineJobRepository, OfferRepository, RentalRepository,
    RoutineRepository, SubscriptionRepository, SubwalletRepository, WalletRepository,
};

#[derive(Clone)]
pub struct EconomyModule {
    pub bank: Rc<Bank>,
    pub coins: Rc<CoinService>,
    pub wallets: Rc<WalletService>,
    pub market: Rc<Market>,
    pub coin_round: Rc<CoinRound>,
    pub payment: Rc<Payment>,
    pub daily_upkeep: Rc<DailyUpkeep>,
    pub mine_jobs: Rc<MineJobService>,
}

impl EconomyModule {
    fn new(registry: &Rc<Registry>) -> Self {
        let world: &WorldRef = registry.world();
        let scheduler = registry.scheduler();
        let db = world.db().clone();
        let banks = Rc::new(BankRepository::new(db.clone(), registry.request()));
        let subscriptions = Rc::new(SubscriptionRepository::new(db.clone()));
        let rentals = Rc::new(RentalRepository::new(db.clone()));
        let coins = Rc::new(CoinRepository::new(db.clone(), registry.request()));
        let offers = Rc::new(OfferRepository::new(db.clone()));
        let wallet_rows = Rc::new(WalletRepository::new(db.clone(), registry.request()));
        let subwallets = Rc::new(SubwalletRepository::new(db.clone(), registry.request()));
        let mine_rows = Rc::new(MineJobRepository::new(db));
        let routine_rows = Rc::new(RoutineRepository::new(world.db().clone()));

        let bank = Rc::new(Bank::new(
            registry,
            banks.clone(),
            subscriptions,
            rentals,
            coins.clone(),
            offers.clone(),
        ));
        let wallets = Rc::new(WalletService::new(
            world,
            wallet_rows.clone(),
            coins.clone(),
            subwallets.clone(),
            offers.clone(),
            registry.request(),
            registry.request(),
        ));
        let coins_service = Rc::new(CoinService::new(
            world,
            services::CoinServiceDependencies {
                coins: coins.clone(),
                subwallets: subwallets.clone(),
                computers: registry.request(),
                networks: registry.request(),
                wallets: registry.request(),
                network_generation: registry.request(),
                mine_jobs: registry.request(),
            },
        ));
        let market = Rc::new(Market::new(
            registry,
            banks,
            coins,
            wallet_rows,
            offers,
            subwallets,
        ));
        let coin_round = Rc::new(CoinRound::new(
            world,
            routines::CoinRoundDependencies {
                computers: registry.request(),
                coins: registry.request(),
                wallets: registry.request(),
                mine_jobs: registry.request(),
                routines: routine_rows.clone(),
                scheduler: scheduler.clone(),
            },
        ));
        let mine_jobs = Rc::new(MineJobService::new(
            world,
            routines::MineJobServiceDependencies {
                computers: registry.request(),
                coins: registry.request(),
                wallets: registry.request(),
                jobs: mine_rows,
                routines: routine_rows,
                work: registry.work_queue(),
                coin_round: registry.request(),
            },
        ));

        Self {
            bank,
            coins: coins_service,
            wallets,
            market,
            coin_round,
            payment: Rc::new(Payment::new(world, registry.request(), scheduler.clone())),
            daily_upkeep: Rc::new(DailyUpkeep::new(world, registry.request(), scheduler)),
            mine_jobs,
        }
    }

    #[must_use]
    pub fn schema() -> DomainSchema {
        DomainSchema::new(
            <Self as Module>::NAME,
            [
                storage::schema::GROUP,
                storage::schema::MINE_SUBSCRIBERS,
                CoinRound::tables(),
                Payment::tables(),
                DailyUpkeep::tables(),
                storage::schema::MINE_VOLATILE,
                storage::schema::MINE_ROUND_VOLATILE,
            ],
        )
        .with_dependencies(&["core"])
    }
}

impl Module for EconomyModule {
    const NAME: &'static str = "economy";

    fn register(registry: &Rc<Registry>) -> Self {
        let module = Self::new(registry);

        registry.register_routine(module.coin_round.clone());
        registry.register_routine(module.payment.clone());
        registry.register_routine(module.daily_upkeep.clone());
        registry.register_schema(Self::schema());
        registry.register_service(module.coin_round.clone());
        registry.register_service(module.payment.clone());
        registry.register_service(module.daily_upkeep.clone());
        registry
            .register_capability::<dyn greyhack_world_effects::WorkOwner>(module.mine_jobs.clone());
        registry.register_service(module.mine_jobs.clone());
        registry.register_service(Rc::new(module.clone()));
        registry.register_service(module.bank.clone());
        registry.register_service(module.coins.clone());
        registry.register_service(module.wallets.clone());
        registry.register_service(module.market.clone());

        module
    }
}
