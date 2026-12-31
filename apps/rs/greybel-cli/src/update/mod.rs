mod check_record;
mod reminder;

use greybel_doctor::ReleaseLookup;
use greybel_toolchain::ReleaseFeed;

pub use self::reminder::UpdateReminder;

pub struct CurrentRelease;

impl CurrentRelease {
    pub const USER_AGENT: &'static str = concat!("greybel/", env!("CARGO_PKG_VERSION"));
    pub const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    pub fn create_lookup() -> ReleaseLookup {
        ReleaseLookup::new(ReleaseFeed::new(), Self::USER_AGENT)
    }
}
