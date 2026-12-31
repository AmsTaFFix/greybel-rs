#![allow(dead_code)]

use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

use mono_dictionary::Dictionary;
use serde_json::Value as Json;

type Hasher = BuildHasherDefault<DefaultHasher>;

pub const KEYS: [&str; 12] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"];

pub fn hash(key: &str) -> u64 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(key)
}

pub fn create_dictionary(keys: &[&'static str]) -> Dictionary<&'static str, usize> {
    let mut dictionary = Dictionary::new();

    for (value, key) in keys.iter().enumerate() {
        dictionary.insert_unique(hash(key), *key, value);
    }

    dictionary
}

pub fn remove(dictionary: &mut Dictionary<&'static str, usize>, key: &str) -> Option<usize> {
    let slot = dictionary.find(hash(key), |other| *other == key)?;

    dictionary.remove_at(slot).map(|(_, value)| value)
}

pub fn collect_keys(dictionary: &Dictionary<&'static str, usize>) -> Vec<&'static str> {
    dictionary.keys().copied().collect()
}

pub fn without_b_and_d() -> (Dictionary<&'static str, usize>, usize) {
    let mut map = create_dictionary(&["a", "b", "c", "d"]);
    let b_slot = map.find(hash("b"), |key| *key == "b").expect("b");

    remove(&mut map, "b");
    remove(&mut map, "d");

    (map, b_slot)
}

pub fn create_grown_dictionary() -> Dictionary<&'static str, usize> {
    let mut map = create_dictionary(&KEYS[..4]);

    remove(&mut map, "c");
    map.insert_unique(hash("x"), "x", 20);
    for (value, key) in KEYS[4..].iter().enumerate() {
        map.insert_unique(hash(key), *key, value + 4);
    }

    map
}

pub fn to_number(value: &Json) -> i64 {
    value.as_i64().expect("an integer")
}

pub fn apply(dictionary: &mut Dictionary<i64, i64>, change: &[Json]) -> bool {
    let hash = |key: i64| Hasher::default().hash_one(key);

    match change[0].as_str().expect("a change") {
        "clear" => {
            dictionary.clear();

            true
        }
        "remove" => {
            let key = to_number(&change[1]);
            let removed_entry = dictionary
                .find(hash(key), |other| *other == key)
                .and_then(|slot| dictionary.remove_at(slot));

            removed_entry.is_some() == change[2].as_bool().expect("a bool")
        }
        "set" => {
            let (key, value) = (to_number(&change[1]), to_number(&change[2]));

            match dictionary.find(hash(key), |other| *other == key) {
                Some(slot) => {
                    *dictionary.get_at_mut(slot).expect("a found slot").1 = value;
                }
                None => {
                    dictionary.insert_unique(hash(key), key, value);
                }
            }

            true
        }
        other => panic!("unknown change {other}"),
    }
}

pub struct Step {
    pub series_index: usize,
    pub step: usize,
    pub change: Vec<Json>,
    pub matches_game: bool,
    pub expected_entries: Vec<(i64, i64)>,
    pub actual_entries: Vec<(i64, i64)>,
    pub len: usize,
    pub indexed_entries: Vec<Option<(i64, i64)>>,
    pub end_entry: Option<(i64, i64)>,
}

pub fn replay(series_list: &[Json]) -> Vec<Step> {
    let mut steps = Vec::new();

    for (series_index, series) in series_list.iter().enumerate() {
        let mut dictionary = Dictionary::new();

        for (step, recorded_step) in series["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .enumerate()
        {
            let change = recorded_step["change"].as_array().expect("a change");
            let matches_game = apply(&mut dictionary, change);
            let expected_entries: Vec<(i64, i64)> = recorded_step["entries"]
                .as_array()
                .expect("entries")
                .iter()
                .map(|entry| (to_number(&entry[0]), to_number(&entry[1])))
                .collect();
            let actual_entries: Vec<(i64, i64)> = dictionary
                .iter()
                .map(|(key, value)| (*key, *value))
                .collect();
            let indexed_entries = (0..expected_entries.len())
                .map(|position| {
                    dictionary
                        .get_index(position)
                        .map(|(key, value)| (*key, *value))
                })
                .collect();

            steps.push(Step {
                series_index,
                step,
                change: change.clone(),
                matches_game,
                len: dictionary.len(),
                end_entry: dictionary
                    .get_index(expected_entries.len())
                    .map(|(key, value)| (*key, *value)),
                expected_entries,
                actual_entries,
                indexed_entries,
            });
        }
    }

    steps
}
