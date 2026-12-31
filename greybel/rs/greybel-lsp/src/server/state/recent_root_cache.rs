use std::collections::VecDeque;

use greybel_documents::Uri;

#[derive(Debug, Default)]
pub(in crate::server) struct RecentRootCache {
    uris: VecDeque<Uri>,
}

impl RecentRootCache {
    pub(in crate::server) const CAPACITY: usize = 8;

    pub(in crate::server) fn record(&mut self, uri: &Uri) {
        self.uris.retain(|root| root != uri);
        self.uris.push_back(uri.clone());

        while self.uris.len() > Self::CAPACITY {
            self.uris.pop_front();
        }
    }

    pub(in crate::server) fn uris(&self) -> impl Iterator<Item = &Uri> {
        self.uris.iter()
    }
}
