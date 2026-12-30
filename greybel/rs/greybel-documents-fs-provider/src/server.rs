use std::rc::Rc;

use duplex_channel::Channel;
use duplex_transport::Driver;
use greybel_documents::{ResourceProvider, Uri};
use greybel_documents_host_provider::protocol::provider::{
    Editor, FindFiles, ReadBinaryFile, ReadFile,
};

use crate::FsProvider;

pub struct DocumentServer;

impl DocumentServer {
    pub fn serve<D: Driver>(channel: &Channel<Editor, D>, provider: FsProvider) {
        let provider = Rc::new(provider);

        channel.handle({
            let provider = Rc::clone(&provider);

            move |request: ReadFile<'static>, response, _next| {
                let content = Uri::parse(&request.uri).ok().and_then(|uri| {
                    ResourceProvider::read(provider.as_ref(), &uri)
                        .ok()
                        .flatten()
                });

                response.respond(content);
            }
        });
        channel.handle({
            let provider = Rc::clone(&provider);

            move |request: ReadBinaryFile<'static>, response, _next| {
                let content = Uri::parse(&request.uri)
                    .ok()
                    .and_then(|uri| provider.read_binary_file(&uri).ok().flatten());

                response.respond(content.map(Into::into));
            }
        });
        channel.handle(move |request: FindFiles<'static>, response, _next| {
            let uris = match request.folder.as_deref().map(Uri::parse) {
                Some(Ok(folder)) => FsProvider::path(&folder).map_or_else(Vec::new, |folder| {
                    FsProvider::find_within_folder(
                        &folder,
                        &request.include,
                        request.exclude.as_deref(),
                    )
                }),
                Some(Err(_)) => Vec::new(),
                None => provider.find(&request.include, request.exclude.as_deref()),
            }
            .iter()
            .map(ToString::to_string)
            .collect();

            response.respond(uris);
        });
    }
}
