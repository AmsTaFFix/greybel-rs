use greyhack_behaviour::{Rng, Word, hash_password};

use crate::{Coin, PriceRecord};

const DEFAULT_COINS: &[&str] = &["Ether", "Bitcoin", "PennyBucks", "GridCoin", "AnonCash"];

pub struct CoinDraft {
    pub coin: Coin,
    /// Plaintext password required by the core password registry.
    pub password: String,
    pub prices: Vec<PriceRecord>,
}

pub fn generate_default_coins(rng: &mut Rng, date: &str) -> Vec<CoinDraft> {
    DEFAULT_COINS
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let round2 = |value: f64| (value * 100.0).round() / 100.0;
            let price = f64::from(rng.draw_in_range(1, 1000));

            let creator_user = rng
                .pick(&["satoshi", "vitalik", "finney", "szabo"])
                .to_string();
            let password = Word::Password.generate(rng);
            let coin = Coin {
                id: greyhack_world_core::CoinId(
                    u32::try_from(index).expect("value fits the target integer type"),
                ),
                name: (*name).to_owned(),
                creator_user,
                creator_password_hash: hash_password(&password),
                address: rng.draw_hex(12),
                cycle_hours: f64::from(rng.draw_in_range(1, 24)),
                last_cycle_at: None,
                reward: 1.0,
                mined_coins: f64::from(rng.draw_in_range(1000, 100_000)),
                max_supply: 100_000_000.0,
                price,
            };
            let prices = [round2(price * 0.9), round2(price * 0.95), price]
                .into_iter()
                .map(|price| PriceRecord {
                    price,
                    date: date.to_owned(),
                })
                .collect();

            CoinDraft {
                coin,
                password,
                prices,
            }
        })
        .collect()
}
