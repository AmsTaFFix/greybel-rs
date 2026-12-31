use greyhack_behaviour::{cap_balance, cap_round_reward};
use greyhack_world_core::{CoinId, Result};

use crate::{Coin, MineJobFailure, PriceRecord};

impl CoinService {
    pub async fn coins(&self) -> Result<Vec<Coin>> {
        self.coins.coins().await
    }

    pub async fn coin_id(&self, name: &str) -> Result<Option<CoinId>> {
        Ok(self.coins.coin_by_name(name).await?.map(|coin| coin.id))
    }

    pub async fn coin(&self, id: CoinId) -> Result<Option<Coin>> {
        self.coins.coin(id).await
    }

    pub async fn coin_by_name(&self, name: &str) -> Result<Option<Coin>> {
        self.coins.coin_by_name(name).await
    }

    pub async fn save_coin(&self, coin: &Coin) -> Result<()> {
        self.coins.save_coin(coin).await
    }

    pub async fn set_coin_password(&self, coin: CoinId, password: &str) -> Result<()> {
        let Some(mut row) = self.coins.coin(coin).await? else {
            return Ok(());
        };

        row.creator_password_hash = self.computers.register_password(password).await?;

        self.coins.save_coin(&row).await
    }

    pub async fn creator_coins(&self, creator_user: &str) -> Result<Vec<Coin>> {
        self.coins.creator_coins(creator_user).await
    }

    pub async fn mine(&self, coin: CoinId, user: &str) -> Result<Result<(), MineJobFailure>> {
        let Some(mut data) = self.coins.coin(coin).await? else {
            return Ok(Err(MineJobFailure::MissingCoin));
        };

        if data.mined_coins >= data.max_supply {
            return Ok(Err(MineJobFailure::ExhaustedSupply(data.name)));
        }

        let Some(mut subwallet) = self.subwallets.subwallet(coin, user).await? else {
            return Ok(Err(MineJobFailure::MissingSubwallet));
        };
        let reward = cap_round_reward(data.reward, data.max_supply, data.mined_coins);

        subwallet.balance = cap_balance(subwallet.balance + reward);
        data.mined_coins += reward;
        self.subwallets.save_subwallet(&subwallet).await?;
        if let Some(wallet) = self.wallets.wallet_by_user(&subwallet.wallet_user).await? {
            self.wallets
                .add_balance(wallet.id, &data.name, reward)
                .await?;
        }

        self.coins.save_coin(&data).await?;

        Ok(Ok(()))
    }
}

pub struct CoinService {
    pub(crate) world: greyhack_world_core::WorldRef,
    pub(crate) coins: std::rc::Rc<crate::storage::CoinRepository>,
    pub(crate) subwallets: std::rc::Rc<crate::storage::SubwalletRepository>,
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) wallets: greyhack_world_modules::Dep<crate::services::WalletService>,
    pub(crate) network_generation:
        greyhack_world_modules::Dep<dyn greyhack_world_core::NetworkGeneration>,
    pub(crate) mine_jobs: greyhack_world_modules::Dep<crate::routines::MineJobService>,
}

pub(crate) struct CoinServiceDependencies {
    pub(crate) coins: std::rc::Rc<crate::storage::CoinRepository>,
    pub(crate) subwallets: std::rc::Rc<crate::storage::SubwalletRepository>,
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) wallets: greyhack_world_modules::Dep<crate::services::WalletService>,
    pub(crate) network_generation:
        greyhack_world_modules::Dep<dyn greyhack_world_core::NetworkGeneration>,
    pub(crate) mine_jobs: greyhack_world_modules::Dep<crate::routines::MineJobService>,
}

impl CoinService {
    pub(crate) fn new(
        world: &greyhack_world_core::WorldRef,
        dependencies: CoinServiceDependencies,
    ) -> Self {
        Self {
            world: world.clone(),
            coins: dependencies.coins,
            subwallets: dependencies.subwallets,
            computers: dependencies.computers,
            networks: dependencies.networks,
            wallets: dependencies.wallets,
            network_generation: dependencies.network_generation,
            mine_jobs: dependencies.mine_jobs,
        }
    }
}

impl CoinService {
    pub async fn insert_coin(&self, coin: &Coin, password: Option<&str>) -> Result<CoinId> {
        self.coins.insert_coin(coin, password).await
    }
}

impl CoinService {
    pub async fn price_history(&self, coin: CoinId) -> Result<Vec<PriceRecord>> {
        self.coins.price_history(coin).await
    }
}

impl CoinService {
    pub async fn insert_price(&self, coin: CoinId, record: &PriceRecord) -> Result<()> {
        self.coins.insert_price(coin, record).await
    }
}

impl CoinService {
    pub async fn record_trade(&self, coin: CoinId, price: i64, amount: i64) -> Result<()> {
        self.coins.record_trade(coin, price, amount).await
    }
}
