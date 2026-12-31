use crate::{Rng, WorkPerformance};

const SUPER_ADMIN_AVERAGE: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkAdmin {
    pub intelligence: u8,
    pub pc_experience: u8,
    pub work_performance: WorkPerformance,
    pub dead_or_fired: bool,
}

impl NetworkAdmin {
    pub fn draw(rng: &mut Rng) -> Self {
        Self {
            intelligence: u8::try_from(rng.draw_in_range(0, 10))
                .expect("value fits the target integer type"),
            pc_experience: u8::try_from(rng.draw_in_range(1, 10))
                .expect("value fits the target integer type"),
            work_performance: *rng.pick(&WorkPerformance::ALL),
            dead_or_fired: false,
        }
    }

    #[must_use]
    pub fn is_super_admin(&self) -> bool {
        self.is_super_admin_by_stats() && !self.dead_or_fired
    }

    #[must_use]
    pub fn is_super_admin_by_stats(&self) -> bool {
        self.work_performance > WorkPerformance::Normal
            && f64::from(self.intelligence + self.pc_experience) / f64::from(2.0_f32)
                >= f64::from(SUPER_ADMIN_AVERAGE)
    }
}
