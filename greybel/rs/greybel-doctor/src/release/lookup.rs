use greybel_toolchain::{ReleaseFeed, ReleaseManifest};
use greyhack_setup::{Downloader, SetupResult};

#[derive(Debug, Clone)]
pub struct ReleaseLookup {
    feed: ReleaseFeed,
    user_agent: String,
}

impl ReleaseLookup {
    #[must_use]
    pub fn new(feed: ReleaseFeed, user_agent: &str) -> Self {
        Self {
            feed,
            user_agent: user_agent.to_owned(),
        }
    }

    pub fn fetch_latest(&self) -> SetupResult<ReleaseManifest> {
        self.feed.fetch_latest(&self.create_downloader())
    }

    pub fn fetch_release(&self, version: &str) -> SetupResult<ReleaseManifest> {
        self.feed.fetch_release(&self.create_downloader(), version)
    }

    #[must_use]
    pub fn user_agent(&self) -> &str {
        &self.user_agent
    }

    fn create_downloader(&self) -> Downloader {
        Downloader::with_user_agent(std::env::temp_dir(), &self.user_agent)
    }
}
