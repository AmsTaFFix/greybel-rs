#[cfg(feature = "program")]
use std::time::Duration;

#[cfg(feature = "program")]
use greybel_io::{CensorMode, KeyRepeat};

use super::Launch;

impl Launch<'_> {
    #[cfg(feature = "program")]
    pub(crate) fn is_pausable(&self) -> bool {
        self.debug || self.pausable.unwrap_or(false)
    }

    /// Absent features enable all; an empty list enables none.
    #[must_use]
    pub fn has_terminal_extension(&self) -> bool {
        self.features
            .as_ref()
            .is_none_or(|features| features.contains(&super::Feature::TerminalExtension))
    }

    #[cfg(feature = "program")]
    #[must_use]
    pub fn find_censor_modes(&self) -> Vec<CensorMode> {
        self.streaming
            .iter()
            .flat_map(|modes| modes.iter())
            .map(|mode| match mode {
                super::StreamingMode::Ip => CensorMode::Ip,
                super::StreamingMode::Url => CensorMode::Url,
                super::StreamingMode::Email => CensorMode::Email,
                super::StreamingMode::Bank => CensorMode::Bank,
            })
            .collect()
    }

    #[cfg(feature = "program")]
    #[must_use]
    pub fn key_release_delay(&self) -> Duration {
        self.key_release_delay
            .map_or(KeyRepeat::DEFAULT_RELEASE_DELAY, |delay| {
                Duration::from_millis(delay.into())
            })
    }
}
