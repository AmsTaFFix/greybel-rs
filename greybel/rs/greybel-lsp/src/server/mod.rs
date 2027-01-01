mod dispatch;
mod documents;
mod features;
#[cfg(not(target_family = "wasm"))]
mod parallel;
mod session;
mod state;

use std::collections::VecDeque;

use gen_lsp_types as lsp;
use greybel_core::Dialect;
use greybel_documents::{Uri, Workspace};
#[cfg(not(target_family = "wasm"))]
use greybel_documents_fs_provider::FsProvider;
use greybel_type_analyzer::{Analyzer, Database, DiagnosticCache, WorkspaceIndex};
use rustc_hash::{FxHashMap, FxHashSet};

use self::documents::{ClientFileTable, DocumentTable, FileWatcher, FolderSearchQueue};
use self::session::ClientSupport;
use self::state::{FetchHandle, FileAccess, Outbound, ProjectTable, RecentRootCache};
use crate::error::{ResponseError, Result};
use crate::input_monitor::InputMonitor;
use crate::message::{Message, Request, RequestId, Response};
use crate::settings::LanguageServerSettings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Initial,
    Active,
    Teardown,
    Exit(i32),
}

pub struct Server {
    state: State,
    settings: LanguageServerSettings,
    client: ClientSupport,
    folders: Vec<Uri>,
    projects: ProjectTable,
    access: FileAccess,
    dialect: Dialect,
    workspace: Workspace<Database>,
    sidx: WorkspaceIndex,
    /// Files that no open document or recent request needs, kept in memory for the next one.
    released_files: FxHashSet<Uri>,
    diagnostic_cache: DiagnosticCache,
    recent_roots: RecentRootCache,
    documents: DocumentTable,
    files: ClientFileTable,
    file_watcher: FileWatcher,
    folder_search: FolderSearchQueue,
    fetch_handle: FetchHandle,
    outbound: Outbound,
    /// With the version of the document that they are of.
    published_diagnostics: FxHashMap<Uri, (i32, Vec<lsp::Diagnostic>)>,
    inbox: VecDeque<Message>,
    /// Requests that wait for the files of the workspace; `None` when nothing is being looked for.
    requests_before_files: Option<Vec<Request>>,
    input: InputMonitor,
    current_request: Option<RequestId>,
    has_deferred_diagnostics: bool,
}

impl Default for Server {
    fn default() -> Self {
        Self::new()
    }
}

impl Server {
    pub const NAME: &str = "greybel-lsp";

    #[must_use]
    pub fn new() -> Self {
        Self::with_database(Database::default())
    }

    #[must_use]
    pub fn with_database(database: Database) -> Self {
        let settings = LanguageServerSettings::default();
        let dialect = Dialect::GreyScript;

        Self {
            state: State::Initial,
            access: FileAccess::Client(settings.create_resolution(&[])),
            workspace: Workspace::with_database(
                database,
                settings.create_document_options(dialect),
            ),
            sidx: WorkspaceIndex::default(),
            released_files: FxHashSet::default(),
            diagnostic_cache: DiagnosticCache::default(),
            recent_roots: RecentRootCache::default(),
            dialect,
            settings,
            client: ClientSupport::default(),
            folders: Vec::new(),
            projects: ProjectTable::default(),
            documents: DocumentTable::default(),
            files: ClientFileTable::default(),
            file_watcher: FileWatcher::default(),
            folder_search: FolderSearchQueue::default(),
            fetch_handle: FetchHandle::default(),
            outbound: Outbound::default(),
            published_diagnostics: FxHashMap::default(),
            inbox: VecDeque::new(),
            requests_before_files: None,
            input: InputMonitor::default(),
            current_request: None,
            has_deferred_diagnostics: false,
        }
    }

    #[cfg(not(target_family = "wasm"))]
    #[must_use]
    pub fn with_local_files() -> Self {
        let mut server = Self::new();

        server.access = FileAccess::Local(FsProvider::new(server.access.resolution().clone()));

        server
    }

    #[must_use]
    pub fn settings(&self) -> &LanguageServerSettings {
        &self.settings
    }

    #[must_use]
    pub fn exit_code(&self) -> Option<i32> {
        match self.state {
            State::Exit(code) => Some(code),
            _ => None,
        }
    }

    fn analyzer(&self) -> Analyzer<'_> {
        Analyzer::with_sidx(&self.workspace, &self.sidx)
    }

    pub fn receive(&mut self, message: Message) -> Vec<Message> {
        self.push(message);

        let mut output = Vec::new();

        while self.has_queued_messages() {
            output.extend(self.process());
        }

        output
    }

    #[must_use]
    pub fn input_monitor(&self) -> InputMonitor {
        self.input.clone()
    }

    /// Queues `message`; pre-processing cancellations produce `RequestCancelled`.
    pub fn push(&mut self, message: Message) {
        self.input.accept(&message);
        self.inbox.push_back(message);
    }

    /// Whether `process` has work left: a message, or the diagnostics that the last call put off.
    #[must_use]
    pub fn has_queued_messages(&self) -> bool {
        !self.inbox.is_empty() || self.has_deferred_diagnostics
    }

    #[must_use]
    pub fn front_request_id(&self) -> Option<&RequestId> {
        match self.inbox.front() {
            Some(Message::Request(request)) => Some(&request.id),
            _ => None,
        }
    }

    /// Defers diagnostics until input queues are empty, avoiding analysis of superseded versions, and to the next call
    /// if this one has output: a response must not wait for the analysis of every program that runs an open file.
    pub fn process(&mut self) -> Vec<Message> {
        self.current_request = None;

        match self.inbox.pop_front() {
            Some(Message::Request(request)) => {
                let response = if self.input.has_cancellation(&request.id) {
                    Some(Response::from_error(
                        Some(request.id),
                        ResponseError::create_cancellation(),
                    ))
                } else {
                    self.current_request = Some(request.id.clone());

                    self.dispatch_request(request)
                };

                self.current_request = None;

                if let Some(response) = response {
                    self.outbound.push(Message::Response(response));
                }
            }
            Some(Message::Notification(notification)) => {
                match InputMonitor::cancellation_id(&notification) {
                    Some(id) => {
                        self.input.forget(&id);

                        let request = self
                            .fetch_handle
                            .remove_request(&id)
                            .or_else(|| self.remove_request_before_files(&id));

                        if let Some(request) = request {
                            self.outbound.push(Message::Response(Response::from_error(
                                Some(request.id),
                                ResponseError::create_cancellation(),
                            )));
                        }
                    }
                    None => self.dispatch_notification(&notification),
                }
            }
            Some(Message::Response(response)) => self.dispatch_response(&response),
            None => {}
        }

        self.run_request_queue();

        let output = self.outbound.take();

        self.has_deferred_diagnostics = self.state == State::Active && !output.is_empty();

        if self.state != State::Active || !output.is_empty() || self.has_queued_input() {
            return output;
        }

        self.has_deferred_diagnostics = self.publish_diagnostics();

        if !self.has_deferred_diagnostics && !self.has_queued_input() {
            self.release_memory();
        }

        self.outbound.take()
    }

    fn run_requests_before_files(&mut self) {
        for request in self
            .requests_before_files
            .take()
            .into_iter()
            .flatten()
            .rev()
        {
            self.inbox.push_front(Message::Request(request));
        }
    }

    fn remove_request_before_files(&mut self, id: &RequestId) -> Option<Request> {
        let requests = self.requests_before_files.as_mut()?;
        let index = requests.iter().position(|request| request.id == *id)?;

        Some(requests.remove(index))
    }

    fn has_queued_input(&self) -> bool {
        !self.inbox.is_empty() || self.input.has_read_ahead_input()
    }

    fn check_cancellation(&self) -> Result<()> {
        match &self.current_request {
            Some(id) if self.input.has_cancellation(id) => {
                Err(ResponseError::create_cancellation())
            }
            _ => Ok(()),
        }
    }
}
