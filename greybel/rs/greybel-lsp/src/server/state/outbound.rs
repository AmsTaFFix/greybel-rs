use gen_lsp_types::{Notification as LspNotification, Request as LspRequest};
use greybel_documents::Uri;
use rustc_hash::FxHashMap;

use crate::message::{Message, Notification, Request, RequestId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::server) enum AwaitedResponse {
    Configuration,
    FileSearch,
    /// Folders to retry with `custom/find-files` if the client rejects `custom/find-folder-files`; empty after the
    /// fallback request.
    FolderSearch(Vec<Uri>),
    ProjectSearch,
    Read(Uri),
    Registration,
}

#[derive(Debug, Default)]
pub(in crate::server) struct Outbound {
    messages: Vec<Message>,
    next_id: i64,
    awaited_responses: FxHashMap<RequestId, AwaitedResponse>,
}

impl Outbound {
    pub(in crate::server) fn push(&mut self, message: Message) {
        self.messages.push(message);
    }

    pub(in crate::server) fn request<R: LspRequest>(
        &mut self,
        params: R::Params,
        expectation: AwaitedResponse,
    ) {
        let id = RequestId::Number(self.next_id);

        self.next_id += 1;
        self.awaited_responses.insert(id.clone(), expectation);
        self.messages
            .push(Message::Request(Request::new::<R>(id, params)));
    }

    pub(in crate::server) fn notify<N: LspNotification>(&mut self, params: N::Params) {
        self.messages
            .push(Message::Notification(Notification::new::<N>(params)));
    }

    pub(in crate::server) fn resolve(&mut self, id: &RequestId) -> Option<AwaitedResponse> {
        self.awaited_responses.remove(id)
    }

    pub(in crate::server) fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    pub(in crate::server) fn take(&mut self) -> Vec<Message> {
        std::mem::take(&mut self.messages)
    }
}
