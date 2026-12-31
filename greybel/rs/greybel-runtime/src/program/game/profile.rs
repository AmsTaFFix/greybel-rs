use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use greybel_core::{Dialect, ParseOutput, ParserOptions, SyntaxFeatures};
use greybel_documents::{AsyncResourceProvider, ResourceRequest, ResourceResponse, Uri};
use greybel_interpreter::compiler::name::FunctionNameTable;
use greybel_interpreter::{FunctionProfile, LineProfile, Location, Profile, ProfileCodeKind};
use greybel_source_map::SourceMap;
use greyhack_message_hook_client::{LineProfileEntry, ProfileEntry};

use super::files::GameSourceTable;
use crate::protocol::Launch;

pub(crate) struct GameProfile {
    source_map: SourceMap,
    names: HashMap<String, FunctionNameTable>,
    sources: GameSourceTable,
}

impl GameProfile {
    pub async fn new(
        source_map: SourceMap,
        sources: GameSourceTable,
        provider: &impl AsyncResourceProvider,
        launch: &Launch<'static>,
    ) -> Self {
        let mut names = HashMap::new();

        for source in source_map.sources() {
            let Ok(uri) = Uri::parse(source) else {
                continue;
            };
            let Ok(ResourceResponse::Content(Some(source))) =
                ResourceRequest::Read(uri.clone()).run_async(provider).await
            else {
                continue;
            };
            let ast = ParseOutput::parse_unsafe(
                &source,
                ParserOptions {
                    dialect: Dialect::GreyScript,
                    filename: uri.to_string(),
                    environment: launch
                        .variables
                        .iter()
                        .map(|(name, value)| (name.clone(), value.clone()))
                        .collect(),
                    strict_mode: launch.strict_mode,
                    syntax_features: SyntaxFeatures::without_names(
                        launch
                            .disabled_syntax
                            .iter()
                            .flat_map(|names| names.iter())
                            .map(String::as_str),
                    ),
                    ..ParserOptions::new(Dialect::GreyScript)
                },
            )
            .ast;

            names.insert(uri.to_string(), FunctionNameTable::new(&ast));
        }

        Self {
            source_map,
            names,
            sources,
        }
    }

    pub fn create(&self, entries: Vec<ProfileEntry>, lines: Vec<LineProfileEntry>) -> Profile {
        let mut functions = Vec::<FunctionProfile>::new();

        for entry in entries {
            let function = self.create_function(entry);

            if let Some(current) = functions.iter_mut().find(|current| {
                current.name == function.name && current.location == function.location
            }) {
                current.calls = current.calls.saturating_add(function.calls);
                current.last_call = current.last_call.max(function.last_call);
                current.total = current.total.saturating_add(function.total);
                current.self_time = current.self_time.saturating_add(function.self_time);
                current.wait_time = current.wait_time.saturating_add(function.wait_time);
            } else {
                functions.push(function);
            }
        }

        let mut profile = Profile::new(functions);

        profile.lines = lines
            .into_iter()
            .map(|entry| {
                let uri = Rc::<str>::from(self.sources.find_uri(&entry.source));

                LineProfile {
                    location: Location {
                        path: Rc::clone(&uri),
                        uri,
                        line: u32::try_from(entry.line_num).unwrap_or(0),
                        character: 1,
                    },
                    hits: entry.hits,
                    self_time: Duration::from_micros(entry.self_microseconds),
                }
            })
            .collect();

        profile
    }

    /// A hook that names the file has already mapped the line through the source map; an older hook reports the
    /// compiled line.
    fn locate(&self, entry: &ProfileEntry) -> Option<(String, u32)> {
        let line = u32::try_from(entry.line_num).unwrap_or(0);

        match &entry.source {
            Some(source) => Some((self.sources.find_uri(source), line)),
            None => self
                .source_map
                .locate(line)
                .map(|location| (location.source.to_owned(), location.line)),
        }
    }

    fn create_function(&self, entry: ProfileEntry) -> FunctionProfile {
        let (name, location) = match entry.native_name {
            Some(name) => {
                let label = if name.is_empty() {
                    None
                } else {
                    Some(name.as_str())
                };

                (ProfileCodeKind::Native(label).create_display_name(), None)
            }
            None => self.locate(&entry).map_or_else(
                || {
                    (
                        ProfileCodeKind::AnonymousFunction.create_display_name(),
                        None,
                    )
                },
                |(source, line)| {
                    let kind = self
                        .names
                        .get(source.as_str())
                        .and_then(|names| names.name_at(line))
                        .map_or(ProfileCodeKind::TopLevel, |name| {
                            name.map_or(
                                ProfileCodeKind::AnonymousFunction,
                                ProfileCodeKind::NamedFunction,
                            )
                        });
                    let uri = Rc::<str>::from(source);
                    let location = Location {
                        path: Rc::clone(&uri),
                        uri,
                        line,
                        character: u32::try_from(entry.column_num).unwrap_or(1).max(1),
                    };

                    (kind.create_display_name(), Some(location))
                },
            ),
        };

        FunctionProfile {
            name,
            location,
            calls: entry.calls,
            last_call: Duration::from_micros(entry.last_call_microseconds),
            total: Duration::from_micros(entry.total_microseconds),
            self_time: Duration::from_micros(entry.self_microseconds),
            wait_time: Duration::from_micros(entry.wait_microseconds),
            after_first_output: None,
        }
    }
}
