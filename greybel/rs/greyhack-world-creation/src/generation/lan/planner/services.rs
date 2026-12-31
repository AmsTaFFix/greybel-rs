use greyhack_behaviour::{NetworkKind, ServiceId};

use super::Planner;
use crate::generation::lan::{Pool, PoolService};

pub(super) fn is_repeatable(service: ServiceId, kind: NetworkKind) -> bool {
    match service {
        ServiceId::Ftp => true,
        ServiceId::Ssh => kind != NetworkKind::RentServer,
        _ => false,
    }
}

pub(super) fn is_main_service(service: ServiceId, kind: NetworkKind) -> bool {
    match service {
        ServiceId::Http | ServiceId::Repository => true,
        ServiceId::Ssh => kind == NetworkKind::RentServer,
        _ => false,
    }
}

impl Planner<'_> {
    pub(super) fn draw_services(&mut self, table: &[(ServiceId, u8, bool)]) -> Vec<PoolService> {
        let entries: Vec<PoolService> = table
            .iter()
            .map(|entry| PoolService {
                service: entry.0,
                chance: entry.1,
                closed: entry.2,
            })
            .collect();
        let guaranteed_count =
            u32::try_from(entries.iter().filter(|entry| entry.chance == 100).count())
                .expect("value fits the target integer type");
        let count = self.draw_range(
            guaranteed_count,
            u32::try_from(entries.len()).expect("value fits the target integer type") + 1,
        );
        let mut result: Vec<PoolService> = entries
            .iter()
            .copied()
            .filter(|entry| entry.chance == 100)
            .collect();
        let chance_entries: Vec<PoolService> = entries
            .iter()
            .copied()
            .filter(|entry| entry.chance != 100)
            .collect();
        let total: u32 = chance_entries
            .iter()
            .map(|entry| u32::from(entry.chance))
            .sum();

        for _ in guaranteed_count..count {
            if total == 0 {
                break;
            }

            let hit = self.draw_range(0, total);
            let mut sum = 0;

            for entry in &chance_entries {
                sum += u32::from(entry.chance);

                if hit < sum {
                    if !result.contains(entry) {
                        result.push(*entry);
                    }

                    break;
                }
            }
        }

        result
    }

    pub(super) fn pool(&mut self, pool: Pool) -> &mut Vec<PoolService> {
        match pool {
            Pool::Public => &mut self.public_services,
            Pool::Private => &mut self.private_services,
        }
    }
}
