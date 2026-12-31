use crate::SECONDS_PER_DAY;
use crate::base::world_seed::WorldSeed;

pub const ACCIDENT_COOLDOWN_SECONDS: u64 = SECONDS_PER_DAY / 2;

const DIGITS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const ENCODED_ADDRESS_LENGTH: usize = 7;
const TAG_LENGTH: usize = 10;
const PLATE_LENGTH: usize = ENCODED_ADDRESS_LENGTH + TAG_LENGTH;
const ADDRESS_LABEL: &str = "license-plate-ip-v4";
const TAG_LABEL: &str = "license-plate-tag-v4";

#[must_use]
pub fn generate_license_plate(seed: &WorldSeed, address: &str, surname: &str) -> Option<String> {
    let address = address.trim();
    let surname = surname.trim().to_lowercase();
    let address_code = seed.permute_u32(ADDRESS_LABEL, parse_address_number(address)?);
    let tag = seed.derive_u64(TAG_LABEL, &[address, &surname]);

    Some(to_base36(u64::from(address_code), ENCODED_ADDRESS_LENGTH) + &to_base36(tag, TAG_LENGTH))
}

#[must_use]
pub fn normalize_license_plate(plate: &str) -> Option<String> {
    let plate = plate.trim().to_uppercase();

    (plate.chars().count() == PLATE_LENGTH && plate.chars().all(|digit| DIGITS.contains(digit)))
        .then_some(plate)
}

#[must_use]
pub fn decode_license_plate_address(seed: &WorldSeed, plate: &str) -> String {
    let plate_code = plate
        .chars()
        .take(ENCODED_ADDRESS_LENGTH)
        .filter_map(|digit| DIGITS.find(digit))
        .fold(0_u64, |number, digit| number * 36 + digit as u64);
    let address = seed.depermute_u32(
        ADDRESS_LABEL,
        u32::try_from(plate_code).expect("value fits the target integer type"),
    );

    address
        .to_be_bytes()
        .map(|octet| octet.to_string())
        .join(".")
}

fn parse_address_number(address: &str) -> Option<u32> {
    address.split('.').try_fold(0_u32, |number, octet| {
        Some((number << 8) | u32::from(octet.parse::<u8>().ok()?))
    })
}

fn to_base36(mut number: u64, length: usize) -> String {
    let mut digits = vec![b'0'; length];

    for digit in digits.iter_mut().rev() {
        *digit = DIGITS.as_bytes()[(number % 36) as usize];
        number /= 36;
    }

    String::from_utf8(digits).expect("base 36 digits")
}
