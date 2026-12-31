use std::hash::{BuildHasher, BuildHasherDefault};
use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use indexmap::IndexMap;
use mono_dictionary::Dictionary;
use rapidhash::fast::RapidHasher;

type Hasher = BuildHasherDefault<RapidHasher<'static>>;
type IndexedMap = IndexMap<u64, u64, Hasher>;

const SIZES: &[usize] = &[2, 4, 8, 16, 1024];

fn to_key(number: usize) -> u64 {
    (number as f64).to_bits()
}

fn hash(key: u64) -> u64 {
    Hasher::default().hash_one(key)
}

fn create_dictionary(size: usize) -> Dictionary<u64, u64> {
    let mut dictionary = Dictionary::new();

    for number in 0..size {
        let key = to_key(number);

        dictionary.insert_unique(hash(key), key, key);
    }

    dictionary
}

fn create_indexed_map(size: usize) -> IndexedMap {
    (0..size)
        .map(|number| (to_key(number), to_key(number)))
        .collect()
}

fn set(dictionary: &mut Dictionary<u64, u64>, key: u64, value: u64) {
    let hash = hash(key);

    match dictionary.find(hash, |other| *other == key) {
        Some(slot) => {
            if let Some((_, old_value)) = dictionary.get_at_mut(slot) {
                *old_value = value;
            }
        }
        None => {
            dictionary.insert_unique(hash, key, value);
        }
    }
}

fn benchmark_build(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("build");

    for &size in SIZES {
        group.bench_with_input(
            BenchmarkId::new("dictionary", size),
            &size,
            |bencher, &size| {
                bencher.iter(|| {
                    let mut dictionary = Dictionary::new();

                    for number in 0..size {
                        set(&mut dictionary, to_key(number), 1);
                    }

                    black_box(dictionary)
                });
            },
        );
        group.bench_with_input(
            BenchmarkId::new("indexmap", size),
            &size,
            |bencher, &size| {
                bencher.iter(|| {
                    let mut map = IndexedMap::default();

                    for number in 0..size {
                        map.insert(to_key(number), 1);
                    }

                    black_box(map)
                });
            },
        );
    }

    group.finish();
}

fn benchmark_get(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("get");

    for &size in SIZES {
        let (dictionary, map) = (create_dictionary(size), create_indexed_map(size));

        let keys: Vec<u64> = (0..size * 2).map(to_key).collect();

        group.bench_function(BenchmarkId::new("dictionary", size), |bencher| {
            bencher.iter(|| {
                keys.iter()
                    .filter_map(|&key| dictionary.get(hash(key), |other| *other == key))
                    .count()
            });
        });
        group.bench_function(BenchmarkId::new("indexmap", size), |bencher| {
            bencher.iter(|| keys.iter().filter_map(|key| map.get(key)).count());
        });
    }

    group.finish();
}

fn benchmark_overwrite(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("overwrite");

    for &size in SIZES {
        let keys: Vec<u64> = (0..size).map(to_key).collect();
        let (mut dictionary, mut map) = (create_dictionary(size), create_indexed_map(size));

        group.bench_function(BenchmarkId::new("dictionary", size), |bencher| {
            bencher.iter(|| {
                for &key in &keys {
                    set(&mut dictionary, key, 2);
                }
            });
        });
        group.bench_function(BenchmarkId::new("indexmap", size), |bencher| {
            bencher.iter(|| {
                for &key in &keys {
                    map.insert(key, 2);
                }
            });
        });
    }

    group.finish();
}

/// The interpreter reads map entries by position.
fn benchmark_positions(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("positions");

    for &size in SIZES {
        let (dictionary, map) = (create_dictionary(size), create_indexed_map(size));

        group.bench_function(BenchmarkId::new("dictionary", size), |bencher| {
            bencher.iter(|| {
                (0..size)
                    .filter_map(|position| dictionary.get_index(position))
                    .map(|(_, value)| *value)
                    .sum::<u64>()
            });
        });
        group.bench_function(BenchmarkId::new("indexmap", size), |bencher| {
            bencher.iter(|| {
                (0..size)
                    .filter_map(|position| map.get_index(position))
                    .map(|(_, value)| *value)
                    .sum::<u64>()
            });
        });
    }

    group.finish();
}

fn benchmark_iterate(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("iterate");

    for &size in SIZES {
        let (dictionary, map) = (create_dictionary(size), create_indexed_map(size));
        let mut vacated_dictionary = create_dictionary(size + size / 4);

        for number in size..size + size / 4 {
            let key = to_key(number);
            let slot = vacated_dictionary.find(hash(key), |other| *other == key);

            vacated_dictionary.remove_at(slot.expect("a key"));
        }

        group.bench_function(BenchmarkId::new("dictionary", size), |bencher| {
            bencher.iter(|| dictionary.values().sum::<u64>());
        });
        group.bench_function(BenchmarkId::new("dictionary-vacated", size), |bencher| {
            bencher.iter(|| vacated_dictionary.values().sum::<u64>());
        });
        group.bench_function(BenchmarkId::new("indexmap", size), |bencher| {
            bencher.iter(|| map.values().sum::<u64>());
        });
    }

    group.finish();
}

fn benchmark_churn(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("churn");

    for &size in SIZES {
        let (mut dictionary, mut map) = (create_dictionary(size), create_indexed_map(size));

        let mut next_number = size;

        group.bench_function(BenchmarkId::new("dictionary", size), |bencher| {
            bencher.iter(|| {
                let old_key = to_key(next_number - size);
                let slot = dictionary.find(hash(old_key), |other| *other == old_key);

                dictionary.remove_at(slot.expect("a key"));
                set(&mut dictionary, to_key(next_number), 1);
                next_number += 1;
            });
        });

        let mut next_number = size;

        group.bench_function(BenchmarkId::new("indexmap", size), |bencher| {
            bencher.iter(|| {
                map.shift_remove(&to_key(next_number - size))
                    .expect("a key");
                map.insert(to_key(next_number), 1);
                next_number += 1;
            });
        });
    }

    group.finish();
}

criterion_group!(
    benchmarks,
    benchmark_build,
    benchmark_get,
    benchmark_overwrite,
    benchmark_positions,
    benchmark_iterate,
    benchmark_churn
);

criterion_main!(benchmarks);
