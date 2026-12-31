use greybel_test_support::future::block_on;
use greyhack_behaviour::{FIRST_VERSION, FileData, LibraryKind, SmartApplianceSettings};
use greyhack_world::{PlayerOptions, World};
use greyhack_world_libraries::Library;

use super::add_library;

pub fn create_world_with_appliance() -> World {
    let mut world = block_on(World::new(&PlayerOptions::default())).expect("a world");
    let player = world.handle.player();
    let settings = SmartApplianceSettings {
        override_enabled: true,
        ..SmartApplianceSettings::new("ACME/FR1", 600, 20)
    };

    block_on(
        world
            .modules
            .smart_devices
            .appliances
            .save_smart_settings(player, Some(&settings)),
    )
    .expect("the smart appliance is saved");
    add_library(
        &mut world,
        player,
        "libsmartappliance.so",
        FileData::from_library_size(0),
        Some(Library {
            kind: LibraryKind::SmartAppliance,
            version: FIRST_VERSION.to_owned(),
            zones: Vec::new(),
        }),
    );

    world
}
