use greybel_documents::{DependencyResolver, ResourceRequest, Uri};

use crate::message::{Request, RequestId};

pub(in crate::server) struct PendingFetch {
    pub entry: Uri,
    pub resolver: DependencyResolver,
    pub batch: Vec<ResourceRequest>,
}

#[derive(Default)]
pub(in crate::server) struct FetchHandle {
    pub active_fetches: Vec<PendingFetch>,
    pub import_search_queries: Vec<(RequestId, Uri)>,
    pub request_queue: Vec<(Request, Vec<Uri>)>,
}

impl FetchHandle {
    pub(in crate::server) fn has_active_fetch(&self, uri: &Uri) -> bool {
        self.active_fetches.iter().any(|fetch| fetch.entry == *uri)
    }

    pub(in crate::server) fn has_active_read(&self, uri: &Uri) -> bool {
        self.active_fetches.iter().any(|fetch| {
            fetch
                .batch
                .iter()
                .any(|request| matches!(request, ResourceRequest::Read(read) if read == uri))
        })
    }

    pub(in crate::server) fn is_idle(&self) -> bool {
        self.active_fetches.is_empty()
            && self.import_search_queries.is_empty()
            && self.request_queue.is_empty()
    }

    pub(in crate::server) fn cancel(&mut self, uri: &Uri) {
        self.active_fetches.retain(|fetch| fetch.entry != *uri);
    }

    /// Every request that waits for a fetch.
    pub(in crate::server) fn take_requests(&mut self) -> impl Iterator<Item = RequestId> {
        let requests = std::mem::take(&mut self.request_queue);
        let queries = std::mem::take(&mut self.import_search_queries);

        requests
            .into_iter()
            .map(|(request, _)| request.id)
            .chain(queries.into_iter().map(|(id, _)| id))
    }

    pub(in crate::server) fn remove_request(&mut self, id: &RequestId) -> Option<Request> {
        let index = self
            .request_queue
            .iter()
            .position(|(request, _)| request.id == *id)?;

        Some(self.request_queue.remove(index).0)
    }
}
