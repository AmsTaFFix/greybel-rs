use gen_lsp_types as lsp;
use greybel_documents::Uri;

use crate::client_requests::{FileRead, FileSearch, FolderSearch};
use crate::message::Response;
use crate::server::Server;
use crate::server::state::AwaitedResponse;

impl Server {
    pub(in crate::server) fn dispatch_response(&mut self, response: &Response) {
        let Some(expectation) = response
            .id
            .as_ref()
            .and_then(|id| self.outbound.resolve(id))
        else {
            return;
        };

        match expectation {
            AwaitedResponse::Configuration => {
                let section = response
                    .result::<lsp::ConfigurationRequest>()
                    .and_then(|values| values.into_iter().next())
                    .filter(|value| !value.is_null());

                self.apply_settings(section.as_ref());
                self.find_files();
            }
            AwaitedResponse::FileSearch => {
                let uris = response.result::<FileSearch>().unwrap_or_default();

                self.handle_find_files(
                    uris.iter().filter_map(|uri| Uri::parse(uri).ok()).collect(),
                );
            }
            AwaitedResponse::FolderSearch(folders) => {
                self.handle_folder_search(folders, response.result::<FolderSearch>());
            }
            AwaitedResponse::ProjectSearch => {
                let uris = response.result::<FileSearch>().unwrap_or_default();

                self.handle_project_files(
                    uris.iter().filter_map(|uri| Uri::parse(uri).ok()).collect(),
                );
            }
            AwaitedResponse::Read(uri) => {
                let content = response.result::<FileRead>().flatten();

                self.handle_file_read(&uri, content);
            }
            AwaitedResponse::Registration => {}
        }
    }
}
