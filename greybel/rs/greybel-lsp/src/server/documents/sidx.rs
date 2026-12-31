use greybel_documents::Uri;
use greybel_type_analyzer::FileIndex;

use crate::server::Server;

impl Server {
    pub(in crate::server) fn sidx_file(&mut self, uri: &Uri, text: &str) {
        let options = self.create_document_options_for(uri);
        let file_index = FileIndex::new(uri, text, &options, |target| {
            self.resolve_relative(uri, target)
        });

        self.sidx.insert(uri.clone(), file_index);
    }
}
