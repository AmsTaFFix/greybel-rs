use mono_random::Random;

use crate::{WorldSeed, is_reserved_ip};

const CONSONANTS: &[u8] = b"bcdfghjklmnpqrstvwxyz";
const VOWELS: &[u8] = b"aeiou";
const CONSONANTS_LABEL: &str = "ip-name-consonants-v1";
const VOWELS_LABEL: &str = "ip-name-vowels-v1";

pub const WEB_PREFIX: &str = "www.";
pub const TOP_LEVEL_DOMAINS: &[&str] = &["com", "net", "org", "info"];
pub const ROUTER_NODE_LABEL: &str = "router-node-v1";

#[must_use]
pub fn generate_network_domain(seed: &WorldSeed, public_ip: &str) -> String {
    let value = public_ip.parse::<std::net::Ipv4Addr>().map_or(0, u32::from);
    let mut random = Random::new(seed.derive_int(ROUTER_NODE_LABEL, &[public_ip]));

    generate_web_domain(
        &LetterTableSet::from_seed(seed).encode_name(value),
        &mut random,
    )
}

#[must_use]
pub fn generate_web_domain(name: &str, random: &mut Random) -> String {
    format!(
        "{}.{}",
        name.to_lowercase(),
        TOP_LEVEL_DOMAINS[random.next_below(TOP_LEVEL_DOMAINS.len())]
    )
}

#[must_use]
pub fn decode_unique_name(seed: &WorldSeed, domain: &str) -> Option<String> {
    let tables = LetterTableSet::from_seed(seed);
    let name = clean_domain_name(domain);
    let mut value = 0_u32;
    let mut consonant = name.encode_utf16().count() % 2 == 1;

    for character in name.bytes() {
        let table = if consonant {
            &tables.consonants
        } else {
            &tables.vowels
        };
        let index = table.iter().position(|candidate| *candidate == character)?;

        value = value
            .wrapping_mul(u32::try_from(table.len()).expect("value fits the target integer type"))
            .wrapping_add(u32::try_from(index).expect("value fits the target integer type"));
        consonant = !consonant;
    }

    let address = std::net::Ipv4Addr::from(value).to_string();

    (!is_reserved_ip(&address) && tables.encode_name(value) == name).then_some(address)
}

#[must_use]
pub fn clean_domain_name(domain: &str) -> String {
    [".org", ".net", ".com", ".info", WEB_PREFIX]
        .into_iter()
        .fold(domain.to_owned(), |text, part| text.replace(part, ""))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LetterTableSet {
    pub consonants: Vec<u8>,
    pub vowels: Vec<u8>,
}

impl LetterTableSet {
    #[must_use]
    pub fn from_seed(seed: &WorldSeed) -> Self {
        Self {
            consonants: shuffle_letters(CONSONANTS, seed.derive_int(CONSONANTS_LABEL, &[])),
            vowels: shuffle_letters(VOWELS, seed.derive_int(VOWELS_LABEL, &[])),
        }
    }

    #[must_use]
    pub fn encode_name(&self, mut value: u32) -> String {
        let mut letters = Vec::new();
        let mut consonant = true;

        while value != 0 {
            let table = if consonant {
                &self.consonants
            } else {
                &self.vowels
            };

            letters.push(
                table[(value
                    % u32::try_from(table.len()).expect("value fits the target integer type"))
                    as usize],
            );
            value /= u32::try_from(table.len()).expect("value fits the target integer type");
            consonant = !consonant;
        }

        letters.reverse();

        String::from_utf8(letters).unwrap_or_default()
    }
}

/// Stable ties match LINQ `OrderBy` (`ShuffleArray`).
fn shuffle_letters(letters: &[u8], seed: i32) -> Vec<u8> {
    let mut random = Random::new(seed);
    let mut letter_keys: Vec<(i32, u8)> = letters
        .iter()
        .map(|letter| (random.next_int(), *letter))
        .collect();

    letter_keys.sort_by_key(|(key, _)| *key);

    letter_keys.into_iter().map(|(_, letter)| letter).collect()
}
