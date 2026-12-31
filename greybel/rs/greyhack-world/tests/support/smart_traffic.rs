use greyhack_behaviour::SECONDS_PER_DAY;
use greyhack_world::World;
use greyhack_world_npcs::Npc;

pub fn find_commute_time(world: &World, npc: &Npc, is_commuting: bool) -> u64 {
    let schedule = npc.schedule.clone();
    let start = world.handle.time_seconds();

    (start..start + 7 * SECONDS_PER_DAY)
        .step_by(60)
        .find(|at| schedule.is_in_transit(*at) == is_commuting)
        .expect("a week has commutes and other times")
}
