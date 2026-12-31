use greyhack_behaviour::{LetterTableSet, decode_unique_name, generate_network_domain};

use crate::support::domains::create_world_seed;

#[test]
fn should_resolve_the_name_an_address_spells() {
    let seed = create_world_seed(7);
    let name = LetterTableSet::from_seed(&seed).encode_name(0x5A0B_0C0D);
    let address = decode_unique_name(&seed, &format!("www.{name}.com"));

    assert_eq!(address.as_deref(), Some("90.11.12.13"));
}

#[test]
fn should_refuse_a_name_that_spells_another_address() {
    let seed = create_world_seed(7);
    let tables = LetterTableSet::from_seed(&seed);
    let name = format!(
        "{}{}",
        tables.consonants[0] as char,
        tables.encode_name(0x5A0B_0C0D)
    );

    assert_eq!(decode_unique_name(&seed, &format!("www.{name}.com")), None);
}

#[test]
fn should_refuse_a_domain_whose_letters_do_not_alternate() {
    let address = decode_unique_name(&create_world_seed(7), "www.nowhere.org");

    assert_eq!(address, None);
}

#[test]
fn should_shuffle_the_letters_by_the_world_seed() {
    let (one, other) = (
        LetterTableSet::from_seed(&create_world_seed(1)),
        LetterTableSet::from_seed(&create_world_seed(2)),
    );

    assert_ne!(
        (one.consonants, one.vowels),
        (other.consonants, other.vowels)
    );
}

#[test]
fn should_name_a_network_by_its_address() {
    let seed = create_world_seed(7);
    let domain = generate_network_domain(&seed, "90.11.12.13");
    let (name, top_level) = domain.split_once('.').unwrap();

    assert_eq!(
        name,
        LetterTableSet::from_seed(&seed).encode_name(0x5A0B_0C0D)
    );
    assert!(["com", "net", "org", "info"].contains(&top_level));
    assert_eq!(generate_network_domain(&seed, "90.11.12.13"), domain);
    assert_eq!(
        decode_unique_name(&seed, &format!("www.{domain}")).as_deref(),
        Some("90.11.12.13")
    );
}
