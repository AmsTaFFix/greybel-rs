use crate::to_world_seconds;

pub const LIBRARY_CHECK_MILLIS: u64 = 900_000;
pub const MAX_WEAKNESS_USES: u32 = 35;
pub const MAX_ZONE_PATCHES: u32 = 3;
pub const MAX_GENERATED_ZONES: u32 = 5;
pub const MAX_SAVED_LIBRARIES: usize = 100;
const DROP_DRAWS: std::ops::RangeInclusive<u32> = 3..=5;
const EXTRA_DRAWS: std::ops::RangeInclusive<u32> = 6..=7;

#[must_use]
pub const fn calculate_library_check_seconds() -> u64 {
    to_world_seconds(LIBRARY_CHECK_MILLIS)
}

#[must_use]
pub fn increment_version(version: &str) -> String {
    let mut parts: Vec<u32> = version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect();

    parts.resize(3, 0);

    if parts[2] < 9 {
        parts[2] += 1;
    } else if parts[1] < 9 {
        parts[2] = 0;
        parts[1] += 1;
    } else {
        parts[0] += 1;
        parts[1] = 0;
        parts[2] = 0;
    }

    format!("{}.{}.{}", parts[0], parts[1], parts[2])
}

#[must_use]
pub const fn increment_use_count(uses: u32) -> u32 {
    if uses <= MAX_WEAKNESS_USES {
        uses + 1
    } else {
        uses
    }
}

#[must_use]
pub const fn has_max_uses(uses: u32) -> bool {
    uses >= MAX_WEAKNESS_USES
}

#[must_use]
pub const fn has_max_zone_patches(patch_count: u32) -> bool {
    patch_count >= MAX_ZONE_PATCHES
}

#[must_use]
pub const fn count_saved_versions_to_prune(version_count: usize) -> usize {
    version_count.saturating_sub(MAX_SAVED_LIBRARIES)
}

#[must_use]
pub fn calculate_replacement_zone_count(
    old_zones: usize,
    zones: usize,
    mut draw: impl FnMut() -> u32,
) -> u32 {
    let mut zones = zones;
    let mut new_zones = 0;

    for _ in 0..old_zones {
        let roll = draw();

        if DROP_DRAWS.contains(&roll) {
            if zones > 1 {
                zones -= 1;

                continue;
            }
        } else if EXTRA_DRAWS.contains(&roll) && new_zones <= MAX_GENERATED_ZONES {
            new_zones += 1;
        }

        zones = zones.saturating_sub(1);
        new_zones += 1;
    }

    new_zones
}
