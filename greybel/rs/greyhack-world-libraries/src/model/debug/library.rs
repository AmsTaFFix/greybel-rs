use greyhack_behaviour::{calculate_auto_patch_time, has_active_patch};
use greyhack_world_core::ComputerId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugChallenge {
    pub description: String,
    pub additional_descriptions: String,
    pub code: String,
    pub correct_code: String,
    pub error_lines: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugLibraryState {
    pub computer: ComputerId,
    pub node: greyhack_world_core::NodeId,
    pub path: String,
    pub seed: i64,
    pub auto_patch_at: Option<u64>,
    pub num_patches: u32,
    pub patch_seed: Option<i64>,
}

impl DebugLibraryState {
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "ChallengeGenerator.GenerateChallenge initializes System.Random with a C# int seed"
    )]
    pub fn generate_challenge(&self) -> DebugChallenge {
        crate::generation::challenge::generate_challenge(self.seed as i32)
    }

    #[must_use]
    pub fn is_patched(&self, now: u64) -> bool {
        has_active_patch(self.seed, self.patch_seed, self.auto_patch_at, now)
    }

    pub fn add_patch(&mut self, now: u64) {
        self.patch_seed = Some(self.seed);
        self.auto_patch_at = Some(calculate_auto_patch_time(now, self.num_patches));
        self.num_patches += 1;
    }

    pub fn reset_num_patches(&mut self) {
        self.num_patches = 0;
        self.auto_patch_at = None;
    }
}
