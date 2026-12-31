use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

const MODULUS: i32 = i32::MAX;
const SEED_BASE: i32 = 161_803_398;
const SEED_COUNT: usize = 56;
const INITIAL_TRAILING_INDEX: usize = 21;

#[derive(Debug, Clone)]
pub struct Random {
    seeds: [i32; SEED_COUNT],
    leading_index: usize,
    trailing_index: usize,
}

impl Random {
    #[must_use]
    pub fn new(seed: i32) -> Self {
        let subtrahend = if seed == i32::MIN {
            i32::MAX
        } else {
            seed.abs()
        };
        let mut seeds = [0; SEED_COUNT];
        let mut previous_seed = SEED_BASE - subtrahend;

        seeds[SEED_COUNT - 1] = previous_seed;

        let mut next_seed = 1;

        for i in 1..SEED_COUNT - 1 {
            let seed_index = (21 * i) % (SEED_COUNT - 1);

            seeds[seed_index] = next_seed;
            next_seed = previous_seed.wrapping_sub(next_seed);
            if next_seed < 0 {
                next_seed = next_seed.wrapping_add(MODULUS);
            }

            previous_seed = seeds[seed_index];
        }

        for _ in 1..5 {
            for i in 1..SEED_COUNT {
                seeds[i] = seeds[i].wrapping_sub(seeds[1 + (i + 30) % (SEED_COUNT - 1)]);
                if seeds[i] < 0 {
                    seeds[i] = seeds[i].wrapping_add(MODULUS);
                }
            }
        }

        Self {
            seeds,
            leading_index: 0,
            trailing_index: INITIAL_TRAILING_INDEX,
        }
    }

    #[must_use]
    pub fn from_entropy() -> Self {
        #[allow(clippy::cast_possible_truncation)]
        let seed = RandomState::new().hash_one(0u8) as i32;

        Self::new(seed)
    }

    fn sample(&mut self) -> i32 {
        self.leading_index = if self.leading_index + 1 >= SEED_COUNT {
            1
        } else {
            self.leading_index + 1
        };
        self.trailing_index = if self.trailing_index + 1 >= SEED_COUNT {
            1
        } else {
            self.trailing_index + 1
        };

        let mut value =
            self.seeds[self.leading_index].wrapping_sub(self.seeds[self.trailing_index]);

        if value == MODULUS {
            value -= 1;
        }

        if value < 0 {
            value = value.wrapping_add(MODULUS);
        }

        self.seeds[self.leading_index] = value;

        value
    }

    pub fn next_int(&mut self) -> i32 {
        self.sample()
    }

    pub fn next_double(&mut self) -> f64 {
        f64::from(self.sample()) * (1.0 / f64::from(MODULUS))
    }

    pub fn next_below(&mut self, upper_bound: usize) -> usize {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let index = (self.next_double() * upper_bound as f64) as usize;

        index
    }
}
