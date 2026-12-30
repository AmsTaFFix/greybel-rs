use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use duplex_channel::Channel;
use duplex_transport::Driver;
use greybel_documents::{FilePattern, Uri};
use greybel_documents_host_provider::protocol::provider::{
    Editor, FindFiles, ReadBinaryFile, ReadFile,
};

pub struct FileEditor {
    files: BTreeMap<String, String>,
    binary_files: BTreeMap<String, Vec<u8>>,
    reads: RefCell<Vec<String>>,
}

impl FileEditor {
    pub fn serve<D: Driver>(channel: &Channel<Editor, D>, files: &[(&str, &str)]) -> Rc<Self> {
        Self::serve_with_binary_files(channel, files, &[])
    }

    pub fn serve_with_binary_files<D: Driver>(
        channel: &Channel<Editor, D>,
        files: &[(&str, &str)],
        binary_files: &[(&str, Vec<u8>)],
    ) -> Rc<Self> {
        let editor = Rc::new(Self {
            files: files
                .iter()
                .map(|(uri, content)| ((*uri).to_owned(), (*content).to_owned()))
                .collect(),
            binary_files: binary_files
                .iter()
                .map(|(uri, content)| ((*uri).to_owned(), content.clone()))
                .collect(),
            reads: RefCell::new(Vec::new()),
        });

        channel.handle({
            let editor = Rc::clone(&editor);

            move |read: ReadFile<'static>, response, _next| {
                editor.reads.borrow_mut().push(read.uri.to_string());
                response.respond(editor.files.get(read.uri.as_ref()).cloned());
            }
        });
        channel.handle({
            let editor = Rc::clone(&editor);

            move |read: ReadBinaryFile<'static>, response, _next| {
                editor.reads.borrow_mut().push(read.uri.to_string());
                response.respond(
                    editor
                        .binary_files
                        .get(read.uri.as_ref())
                        .cloned()
                        .or_else(|| {
                            editor
                                .files
                                .get(read.uri.as_ref())
                                .map(|content| content.as_bytes().to_vec())
                        })
                        .map(Into::into),
                );
            }
        });
        channel.handle({
            let editor = Rc::clone(&editor);

            move |find: FindFiles<'static>, response, _next| {
                response.respond(editor.find_files(&find));
            }
        });

        editor
    }

    fn find_files(&self, find: &FindFiles<'_>) -> Vec<String> {
        let Some(folder) = find
            .folder
            .as_deref()
            .and_then(|folder| Uri::parse(folder).ok())
        else {
            return self.files.keys().cloned().collect();
        };
        let Some(pattern) = FilePattern::new(&find.include, find.exclude.as_deref()) else {
            return Vec::new();
        };

        self.files
            .keys()
            .chain(self.binary_files.keys())
            .filter(|uri| {
                Uri::parse(uri)
                    .is_ok_and(|uri| pattern.includes_uri(std::slice::from_ref(&folder), &uri))
            })
            .cloned()
            .collect()
    }

    pub fn reads(&self) -> Vec<String> {
        self.reads.borrow().clone()
    }
}
