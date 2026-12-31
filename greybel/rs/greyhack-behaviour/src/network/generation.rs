use std::ops::RangeInclusive;

use crate::{DeviceKind, NetworkKind, Rng};

pub const NPCS_PER_NETWORK: RangeInclusive<u32> = 1..=3;

const COMPUTER_WEIGHT: u32 = 70;
const GADGET_WEIGHT: u32 = 35;
const MAX_CAMERAS: u32 = 6;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DeviceDraw {
    cameras: u32,
    fridge: bool,
    microwave: bool,
}

impl DeviceDraw {
    #[must_use]
    pub fn cameras(&self) -> u32 {
        self.cameras
    }

    pub fn add_camera(&mut self) {
        self.cameras += 1;
    }

    pub fn draw(&mut self, rng: &mut Rng, network_kind: NetworkKind) -> DeviceKind {
        let mut candidates = vec![(DeviceKind::Computer, COMPUTER_WEIGHT)];

        if self.cameras < MAX_CAMERAS && network_kind != NetworkKind::Residential {
            candidates.push((DeviceKind::Camera, GADGET_WEIGHT));

            if !self.fridge {
                candidates.push((DeviceKind::Fridge, GADGET_WEIGHT));
                self.fridge = true;
            }

            if !self.microwave {
                candidates.push((DeviceKind::Microwave, GADGET_WEIGHT));
                self.microwave = true;
            }
        }

        let total: u32 = candidates.iter().map(|(_, weight)| weight).sum();
        let hit = rng.draw_in_range(0, total - 1);
        let mut sum = 0;

        for (kind, weight) in candidates {
            sum += weight;

            if hit < sum {
                return kind;
            }
        }

        DeviceKind::Computer
    }
}

#[must_use]
pub fn select_admin_candidates<K: PartialEq>(computers: &[K]) -> Vec<usize> {
    let shared_kind_indexes: Vec<usize> = (0..computers.len())
        .filter(|&index| {
            computers
                .iter()
                .filter(|other| **other == computers[index])
                .count()
                > 1
        })
        .collect();

    if shared_kind_indexes.is_empty() {
        (0..computers.len()).collect()
    } else {
        shared_kind_indexes
    }
}
