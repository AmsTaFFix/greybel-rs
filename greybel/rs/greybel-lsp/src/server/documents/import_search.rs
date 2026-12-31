use greybel_documents::Uri;
use rustc_hash::FxHashSet;

use crate::client_requests::ImportSearch;
use crate::error::ResponseError;
use crate::message::{Message, Request, Response};
use crate::server::Server;

impl Server {
    pub(in crate::server) fn handle_import_search(&mut self, request: Request) -> Option<Response> {
        let params = match request.params::<ImportSearch>() {
            Ok(params) => params,
            Err(error) => {
                return Some(Response::from_error(
                    Some(request.id),
                    ResponseError::create_invalid_params(error.to_string()),
                ));
            }
        };
        let Ok(uri) = Uri::parse(&params.uri) else {
            return Some(Response::from_error(
                Some(request.id),
                ResponseError::create_invalid_params(format!("{} isn't a URI", params.uri)),
            ));
        };

        self.fetch_handle
            .import_search_queries
            .push((request.id, uri.clone()));
        self.load(&uri);

        None
    }

    pub(in crate::server) fn respond_import_searches(&mut self) {
        let queries = std::mem::take(&mut self.fetch_handle.import_search_queries);

        for (id, uri) in queries {
            if self.fetch_handle.has_active_fetch(&uri) {
                self.fetch_handle.import_search_queries.push((id, uri));

                continue;
            }

            let uris = self.collect_imports(&uri);

            self.outbound
                .push(Message::Response(Response::from_result::<ImportSearch>(
                    id, uris,
                )));
        }
    }

    fn collect_imports(&self, entry: &Uri) -> Vec<String> {
        let db = self.workspace.db();
        let Some(file) = self.workspace.file(entry) else {
            return Vec::new();
        };
        let mut known_files = FxHashSet::from_iter([file]);
        let mut queue = vec![file];
        let mut uris = Vec::new();
        let mut index = 0;

        while let Some(&current) = queue.get(index) {
            index += 1;

            for &(_, target) in current.resolved_imports(db) {
                if !known_files.insert(target) || target.text(db).is_none() {
                    continue;
                }

                uris.push(target.uri(db).to_string());
                queue.push(target);
            }
        }

        uris
    }
}
