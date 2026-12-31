pub(crate) use greyhack_behaviour::generate_web_domain;
use greyhack_behaviour::{Gender, LOWERCASE_ALPHANUMERIC, Rng, ServiceId, Word, WorldSeed};
use greyhack_world_services::{Crime, Grade, Offense, Record, RecordDatabase, RecordKind, Subject};
use mono_random::Random;

#[expect(
    clippy::cast_precision_loss,
    reason = "Router.CrearFichaEstudiantes computes student marks with C# floats"
)]
pub(crate) fn generate_records(
    rng: &mut Rng,
    service: ServiceId,
    domain: &str,
) -> Option<RecordDatabase> {
    let kind = match service {
        ServiceId::Criminals => RecordKind::Police,
        ServiceId::Students => RecordKind::Student,
        _ => return None,
    };
    let count = rng.draw_in_range(15, 30);
    let records = (0..count)
        .map(|_| {
            let surname = Word::Surname.generate(rng);
            let first_name = Gender::pick(rng).draw_first_name(rng);
            let phone = rng.draw_phone();
            let age = i32::try_from(rng.draw_in_range(18, 80)).expect("the age range fits i32");
            let person_id = rng.next_u64().to_string();
            let mut record = Record {
                phone,
                mail_address: format!("{surname}@{domain}"),
                full_name: format!("{first_name} {surname}"),
                age,
                person_id,
                kind,
                ..Record::default()
            };

            if kind == RecordKind::Police {
                record.offenses = Some(
                    (0..i32::try_from(rng.draw_in_range(1, 4)).expect("the range fits i32"))
                        .map(|id| Offense {
                            id,
                            crime: *rng.pick(Crime::ALL),
                            start_year: i32::try_from(rng.draw_in_range(1990, 1999))
                                .expect("the year range fits i32"),
                        })
                        .collect(),
                );
            } else {
                let mut subjects = Subject::ALL.to_vec();

                record.grades = Some(
                    (0..rng.draw_in_range(1, 3))
                        .map(|_| Grade {
                            subject: rng.take(&mut subjects),
                            mark: rng.draw_in_range(0, 1000) as f32 / 100.0,
                        })
                        .collect(),
                );
            }

            record
        })
        .collect();

    Some(RecordDatabase { records })
}

pub struct WifiGenerator<'a> {
    seed: &'a WorldSeed,
}

impl<'a> WifiGenerator<'a> {
    #[must_use]
    pub const fn new(seed: &'a WorldSeed) -> Self {
        Self { seed }
    }

    #[must_use]
    pub fn generate_names(&self, addresses: &[&str]) -> (String, String) {
        generate_wifi_names(self.seed, addresses)
    }
}

pub(crate) fn generate_wifi_names(seed: &WorldSeed, addresses: &[&str]) -> (String, String) {
    let mut random = Random::new(seed.derive_int("wifi-public-v1", addresses));
    let bssid = (0..6)
        .map(|_| format!("{:02X}", random.next_below(256)))
        .collect::<Vec<_>>()
        .join(":");
    let roll = random.next_below(7);
    let name = Word::Corporation.generate_with_index(|length| random.next_below(length));
    let essid = if roll < 3 {
        let length = random.next_below(3) + 3;
        let suffix = (0..length)
            .map(|_| {
                char::from(LOWERCASE_ALPHANUMERIC[random.next_below(LOWERCASE_ALPHANUMERIC.len())])
            })
            .collect::<String>()
            .to_uppercase();

        format!("{name}_{suffix}")
    } else {
        name
    };

    (bssid, essid)
}
